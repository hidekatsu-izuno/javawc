import java.io.*;
import java.security.*;
import java.security.KeyRep.Type;
import java.util.Arrays;
import java.util.Base64;

public class KeyRepProbe {
    static final class Exposed extends KeyRep {
        Exposed(Type kind, String algorithm, String format, byte[] bytes) {
            super(kind, algorithm, format, bytes);
        }
        Key resolve() throws ObjectStreamException {
            return (Key) super.readResolve();
        }
    }

    static void invalid(Type kind, String algorithm, String format) throws Exception {
        try {
            new Exposed(kind, algorithm, format, new byte[0]).resolve();
            throw new AssertionError();
        } catch (NotSerializableException ex) {
            Throwable cause = ex.getCause();
            System.out.println(ex.getMessage() + " " + (cause == null ? "-" : cause.getClass().getName()));
        }
    }

    public static void main(String[] args) throws Exception {
        for (Type kind : Type.values()) {
            if (Type.valueOf(kind.name()) != kind) throw new AssertionError();
            System.out.println(kind + " " + kind.ordinal());
        }
        try {
            new KeyRep(null, "AES", "RAW", new byte[1]);
            throw new AssertionError();
        } catch (NullPointerException expected) {
            System.out.println(expected.getMessage());
        }
        byte[] key = {4, 3, 2, 1};
        KeyRep proxy = new KeyRep(Type.SECRET, "AES", "raw", key);
        key[0] = 0;
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (ObjectOutputStream out = new ObjectOutputStream(bytes)) {
            out.writeObject(proxy);
        }
        System.out.println(Base64.getEncoder().encodeToString(bytes.toByteArray()));
        try (ObjectInputStream in = new ObjectInputStream(new ByteArrayInputStream(bytes.toByteArray()))) {
            Key restored = (Key) in.readObject();
            System.out.println(restored.getAlgorithm() + " " + Arrays.toString(restored.getEncoded()));
        }
        invalid(Type.PRIVATE, "RSA", "raw");
        invalid(Type.SECRET, "AES", "RAW");
        invalid(Type.PUBLIC, "UnknownAlgorithm", "x.509");
        KeyPair pair = KeyPairGenerator.getInstance("RSA").generateKeyPair();
        for (Key source : new Key[]{pair.getPublic(), pair.getPrivate()}) {
            Type type = source instanceof PublicKey ? Type.PUBLIC : Type.PRIVATE;
            Key restored = new Exposed(type, "RSA", source.getFormat(), source.getEncoded()).resolve();
            if (!Arrays.equals(source.getEncoded(), restored.getEncoded())) throw new AssertionError();
            System.out.println(restored.getFormat());
        }
    }
}
