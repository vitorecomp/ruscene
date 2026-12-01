//! An indexed 128-bit internet address field and the queries that find it,
//! Lucene's `InetAddressPoint`.
//!
//! Every address is widened to 16 bytes: an IPv4 address is written as its
//! RFC 4291 IPv4-mapped IPv6 form (`::ffff:a.b.c.d`), so a single field holds
//! both families and an IPv4 range sorts inside the IPv6 space. The field is a
//! one-dimensional points field holding that encoding, and the queries are
//! packed ranges and sets over it.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use super::field::Field;
use crate::error::{Error, Result};
use crate::search::{PointInSetQuery, PointRangeQuery, Query};
use crate::util::numeric::{add_be_bytes, subtract_be_bytes};

/// The number of bytes per dimension: 128 bits, Lucene's `InetAddressPoint.BYTES`.
pub const BYTES: usize = 16;

/// The RFC 4291 IPv4-mapped IPv6 prefix, Lucene's `InetAddressPoint.IPV4_PREFIX`.
const IPV4_PREFIX: [u8; 12] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xff];

/// The smallest address, Lucene's `InetAddressPoint.MIN_VALUE`.
pub const MIN_VALUE: IpAddr = IpAddr::V6(Ipv6Addr::UNSPECIFIED);

/// The largest address, Lucene's `InetAddressPoint.MAX_VALUE`.
pub const MAX_VALUE: IpAddr = IpAddr::V6(Ipv6Addr::new(
    0xffff, 0xffff, 0xffff, 0xffff, 0xffff, 0xffff, 0xffff, 0xffff,
));

/// Widens an address to its 16-byte encoding, Lucene's
/// `InetAddressPoint.encode`.
///
/// An IPv4 address becomes its RFC 4291 IPv4-mapped IPv6 form; an IPv6 address
/// is already 16 bytes.
pub fn encode(value: IpAddr) -> [u8; BYTES] {
    let mut bytes = [0u8; BYTES];
    match value {
        IpAddr::V4(address) => {
            bytes[..IPV4_PREFIX.len()].copy_from_slice(&IPV4_PREFIX);
            bytes[IPV4_PREFIX.len()..].copy_from_slice(&address.octets());
        }
        IpAddr::V6(address) => bytes.copy_from_slice(&address.octets()),
    }
    bytes
}

/// Narrows a 16-byte encoding back to an address, Lucene's
/// `InetAddressPoint.decode`.
///
/// Like Java's `InetAddress.getByAddress`, an IPv4-mapped encoding decodes to an
/// IPv6 address rather than collapsing back to its IPv4 form.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when `value` is not 16 bytes.
pub fn decode(value: &[u8]) -> Result<IpAddr> {
    let bytes: [u8; BYTES] = value.try_into().map_err(|_| {
        Error::illegal_argument(format!(
            "encoded bytes are of incorrect length: expected {BYTES}, got {}",
            value.len()
        ))
    })?;
    Ok(IpAddr::V6(Ipv6Addr::from(bytes)))
}

/// The address that compares immediately above `address`, Lucene's
/// `InetAddressPoint.nextUp`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when `address` is [`MAX_VALUE`].
pub fn next_up(address: IpAddr) -> Result<IpAddr> {
    if address == MAX_VALUE {
        return Err(Error::illegal_argument(format!(
            "Overflow: there is no greater IpAddr than {address}"
        )));
    }
    let mut delta = [0u8; BYTES];
    delta[BYTES - 1] = 1;
    decode(&add_be_bytes(&encode(address), &delta))
}

/// The address that compares immediately below `address`, Lucene's
/// `InetAddressPoint.nextDown`.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when `address` is [`MIN_VALUE`].
pub fn next_down(address: IpAddr) -> Result<IpAddr> {
    if address == MIN_VALUE {
        return Err(Error::illegal_argument(format!(
            "Underflow: there is no smaller IpAddr than {address}"
        )));
    }
    let mut delta = [0u8; BYTES];
    delta[BYTES - 1] = 1;
    decode(&subtract_be_bytes(&encode(address), &delta))
}

/// The raw address bytes without the IPv4 mapping, Lucene's
/// `InetAddress.getAddress`.
fn raw_bytes(value: IpAddr) -> Vec<u8> {
    match value {
        IpAddr::V4(address) => address.octets().to_vec(),
        IpAddr::V6(address) => address.octets().to_vec(),
    }
}

/// Rebuilds an address from raw bytes of a family's natural width.
fn from_raw_bytes(bytes: Vec<u8>) -> IpAddr {
    if bytes.len() == 4 {
        IpAddr::V4(Ipv4Addr::new(bytes[0], bytes[1], bytes[2], bytes[3]))
    } else {
        let mut octets = [0u8; BYTES];
        octets.copy_from_slice(&bytes);
        IpAddr::V6(Ipv6Addr::from(octets))
    }
}

/// Indexable fields for an address, Lucene's
/// `InetAddressPoint(String, InetAddress)`.
///
/// The result is a single one-dimensional points field; it is the same field
/// [`Field::inet_address_point`] builds.
pub fn point_indexable_fields(name: impl Into<String>, value: IpAddr) -> Vec<Field> {
    vec![Field::inet_address_point(name, value)]
}

/// Creates a query matching an exact address, Lucene's
/// `InetAddressPoint.newExactQuery`.
pub fn new_exact_query(field: impl Into<String>, value: IpAddr) -> Box<dyn Query> {
    new_range_query(field, value, value)
}

/// Creates a query matching a CIDR network range, Lucene's
/// `InetAddressPoint.newPrefixQuery`.
///
/// The lower bound zeroes the host bits of `value` and the upper bound fills
/// them with ones, over the address's own family's bytes.
///
/// # Errors
///
/// Returns [`crate::error::Error::IllegalArgument`] when `prefix_length` is not `0..=32`
/// for an IPv4 address or `0..=128` for an IPv6 address.
pub fn new_prefix_query(
    field: impl Into<String>,
    value: IpAddr,
    prefix_length: usize,
) -> Result<Box<dyn Query>> {
    let mut lower = raw_bytes(value);
    let mut upper = raw_bytes(value);
    let bits = 8 * lower.len();
    if prefix_length > bits {
        return Err(Error::illegal_argument(format!(
            "illegal prefixLength '{prefix_length}'. Must be 0-32 for IPv4 ranges, \
             0-128 for IPv6 ranges"
        )));
    }
    for index in prefix_length..bits {
        let mask = 1u8 << (7 - (index & 7));
        lower[index >> 3] &= !mask;
        upper[index >> 3] |= mask;
    }
    Ok(new_range_query(
        field,
        from_raw_bytes(lower),
        from_raw_bytes(upper),
    ))
}

/// Creates a query matching a range of addresses, Lucene's
/// `InetAddressPoint.newRangeQuery`.
///
/// The range is inclusive. A half-open range is written with [`MIN_VALUE`] or
/// [`MAX_VALUE`] as a bound, and an exclusive range with [`next_up`] or
/// [`next_down`].
pub fn new_range_query(
    field: impl Into<String>,
    lower_value: IpAddr,
    upper_value: IpAddr,
) -> Box<dyn Query> {
    Box::new(PointRangeQuery::new(
        field,
        1,
        encode(lower_value).to_vec(),
        encode(upper_value).to_vec(),
    ))
}

/// Creates a query matching any of a set of addresses, Lucene's
/// `InetAddressPoint.newSetQuery`.
pub fn new_set_query(field: impl Into<String>, values: &[IpAddr]) -> Box<dyn Query> {
    let mut packed: Vec<Vec<u8>> = values.iter().map(|value| encode(*value).to_vec()).collect();
    packed.sort_unstable();
    packed.dedup();
    Box::new(PointInSetQuery::new(field, packed))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(text: &str) -> IpAddr {
        text.parse().unwrap()
    }

    #[test]
    fn ipv4_is_mapped_into_the_ipv6_space() {
        assert_eq!(
            encode(ip("1.2.3.4")),
            [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xff, 1, 2, 3, 4]
        );
        // Decoding does not collapse the mapping back, exactly like Java's
        // `InetAddress.getByAddress`.
        assert_eq!(
            decode(&encode(ip("1.2.3.4"))).unwrap(),
            ip("::ffff:1.2.3.4")
        );
    }

    #[test]
    fn an_ipv6_address_is_sixteen_bytes_verbatim() {
        let address = ip("2001:db8::1");
        assert_eq!(
            encode(address),
            [0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]
        );
        assert_eq!(decode(&encode(address)).unwrap(), address);
    }

    #[test]
    fn decode_rejects_the_wrong_length() {
        assert!(decode(&[0; 4]).is_err());
        assert!(decode(&[0; 17]).is_err());
    }

    #[test]
    fn the_bounds_are_the_two_extremes() {
        assert_eq!(encode(MIN_VALUE), [0u8; BYTES]);
        assert_eq!(encode(MAX_VALUE), [0xffu8; BYTES]);
        assert_eq!(decode(&[0u8; BYTES]).unwrap(), MIN_VALUE);
        assert_eq!(decode(&[0xffu8; BYTES]).unwrap(), MAX_VALUE);
    }

    #[test]
    fn next_up_and_next_down_step_by_one() {
        assert_eq!(next_up(ip("1.2.3.4")).unwrap(), ip("::ffff:1.2.3.5"));
        assert_eq!(next_down(ip("1.2.3.4")).unwrap(), ip("::ffff:1.2.3.3"));
        assert_eq!(
            next_up(ip("2001:db8::ffff:ffff:ffff:ffff")).unwrap(),
            ip("2001:db8:0:1::")
        );
        assert!(next_up(MAX_VALUE).is_err());
        assert!(next_down(MIN_VALUE).is_err());
    }

    #[test]
    fn a_prefix_zeroes_the_host_bits() {
        // A /24 over an IPv4 address covers the whole last octet.
        let query = new_prefix_query("address", ip("1.2.3.4"), 24).unwrap();
        assert!(query.describe().starts_with("address:"));
        // The same range built by hand matches the masked bounds.
        let lower = encode(ip("1.2.3.0"));
        let upper = encode(ip("1.2.3.255"));
        assert_eq!(
            new_range_query("address", ip("1.2.3.0"), ip("1.2.3.255")).describe(),
            PointRangeQuery::new("address", 1, lower.to_vec(), upper.to_vec()).describe()
        );

        assert!(new_prefix_query("address", ip("1.2.3.4"), 33).is_err());
        assert!(new_prefix_query("address", ip("::1"), 129).is_err());
        assert!(new_prefix_query("address", ip("::1"), 128).is_ok());
    }
}
