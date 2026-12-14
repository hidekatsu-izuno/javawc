import java.io.DataInputStream;

// Java 8 base entry of a multi-release JAR. The Java 25 overlay decodes
// the same resource using the final foreign memory API.
public class ForeignArchiveProbe {
    public static void main(String[] args) throws Exception {
        try (DataInputStream in = new DataInputStream(
                ForeignArchiveProbe.class.getResourceAsStream("/records.bin"))) {
            int count = in.readUnsignedByte();
            long total = 0;
            for (int i = 0; i < count; i++) total += in.readInt();
            System.out.println("stream " + count + " " + total);
        }
    }
}
