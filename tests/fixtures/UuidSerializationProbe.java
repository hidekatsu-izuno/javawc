import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.io.ObjectStreamClass;
import java.nio.file.Files;
import java.nio.file.Paths;
import java.util.UUID;

public final class UuidSerializationProbe {
    public static void main(String[] args) throws Exception {
        UUID first = UUID.fromString("F81D4FAE-7DEC-11D0-A765-00A0C91E6BF6");
        UUID second = UUID.fromString("00000000-0000-0000-ffff-ffffffffffff");
        byte[] encoded;
        if (args.length != 0 && args[0].equals("read")) {
            encoded = Files.readAllBytes(Paths.get(args[1]));
        } else {
            ByteArrayOutputStream bytes = new ByteArrayOutputStream();
            try (ObjectOutputStream write = new ObjectOutputStream(bytes)) {
                write.writeObject(first);
                write.writeObject(second);
                write.writeObject(first);
            }
            encoded = bytes.toByteArray();
            if (args.length != 0) Files.write(Paths.get(args[1]), encoded);
        }
        int hash = 0;
        for (byte code : encoded) hash = 31 * hash + (code & 255);
        System.out.println(encoded.length + ":" + hash + ":" + ObjectStreamClass.lookup(UUID.class).getSerialVersionUID());
        try (ObjectInputStream read = new ObjectInputStream(new ByteArrayInputStream(encoded))) {
            UUID decodedFirst = (UUID) read.readObject();
            UUID decodedSecond = (UUID) read.readObject();
            System.out.println(decodedFirst.equals(first) + ":" + decodedSecond.equals(second)
                    + ":" + (read.readObject() == decodedFirst) + ":" + decodedFirst.version());
        }
    }
}
