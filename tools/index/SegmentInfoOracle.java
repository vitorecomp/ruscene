import org.apache.lucene.codecs.Codec;
import org.apache.lucene.codecs.lucene99.Lucene99SegmentInfoFormat;
import org.apache.lucene.index.*;
import org.apache.lucene.store.*;
import org.apache.lucene.util.Version;
import java.lang.reflect.Field;
import java.util.*;

/**
 * Prints the `.si` and `segments_N` bytes Lucene 10.6.0 writes for a segment
 * with fixed ids, so ruscene can pin its own writer to the reference layout.
 *
 * <p>The goldens hardcoded in {@code src/index/segment_info.rs} and
 * {@code src/index/segment_infos.rs} are the output of this program. The
 * diagnostics, attributes and file sets are kept empty/singleton because
 * Lucene iterates them in {@link HashMap}/{@link HashSet} order, which is not
 * stable across JVMs; the random commit id in the `segments_N` header is not
 * reproducible at all and is masked in the Rust test.
 *
 * <p>Compile and run against the real lucene-core 10.6.0 jar, e.g.:
 *
 * <pre>{@code
 * javac -cp lucene-core-10.6.0.jar SegmentInfoOracle.java
 * java  -cp .:lucene-core-10.6.0.jar SegmentInfoOracle
 * }</pre>
 */
public class SegmentInfoOracle {
  static String hex(byte[] b) {
    StringBuilder sb = new StringBuilder();
    for (byte x : b) sb.append(String.format("%02x", x));
    return sb.toString();
  }

  static byte[] readAll(Directory dir, String file) throws Exception {
    byte[] bytes = new byte[(int) dir.fileLength(file)];
    try (IndexInput in = dir.openInput(file, IOContext.DEFAULT)) {
      in.readBytes(bytes, 0, bytes.length);
    }
    return bytes;
  }

  static byte[] fixedId(int base) {
    byte[] id = new byte[16];
    for (int i = 0; i < 16; i++) id[i] = (byte) (base + i);
    return id;
  }

  public static void main(String[] args) throws Exception {
    // ---- .si ---------------------------------------------------------------
    Directory siDir = new ByteBuffersDirectory();
    byte[] siId = fixedId(0x10);
    SegmentInfo si =
        new SegmentInfo(
            siDir,
            Version.fromBits(10, 6, 0),
            Version.fromBits(10, 6, 0),
            "_0",
            3,
            false,
            false,
            null,
            Map.of(),
            siId,
            Map.of(),
            null);
    // A single file keeps the HashSet iteration order deterministic.
    si.setFiles(List.of("_0.si"));
    new Lucene99SegmentInfoFormat().write(siDir, si, IOContext.DEFAULT);
    System.out.println("si " + hex(readAll(siDir, "_0.si")));

    // ---- segments_N --------------------------------------------------------
    Directory segDir = new ByteBuffersDirectory();
    SegmentInfo segInfo =
        new SegmentInfo(
            segDir,
            Version.fromBits(10, 6, 0),
            Version.fromBits(10, 6, 0),
            "_0",
            3,
            false,
            false,
            Codec.getDefault(),
            Map.of(),
            siId,
            Map.of(),
            null);
    segInfo.setFiles(List.of("_0.si"));
    SegmentCommitInfo sci =
        new SegmentCommitInfo(segInfo, 0, 0, -1L, -1L, -1L, fixedId(0x20));
    SegmentInfos infos = new SegmentInfos(10);
    infos.setNextWriteGeneration(1);
    Field vf = SegmentInfos.class.getDeclaredField("version");
    vf.setAccessible(true);
    vf.setLong(infos, 4L);
    Field cf = SegmentInfos.class.getDeclaredField("counter");
    cf.setAccessible(true);
    cf.setLong(infos, 1L);
    infos.add(sci);
    IndexOutput out = segDir.createOutput("segments_1", IOContext.DEFAULT);
    infos.write(out);
    out.close();
    System.out.println("segments " + hex(readAll(segDir, "segments_1")));
  }
}
