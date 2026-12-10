// The Generate entry point writes values.bin on a reference JVM.
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.FileOutputStream;
import java.io.InvalidObjectException;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.io.Serializable;
import java.util.Arrays;

public class ObjectStreamValuesProbe {
    private static int plainInitializations;
    private static int serialInitializations;
    private static int enumInitializations;

    static final class Plain {
        static { plainInitializations++; }
    }

    static final class Serial implements Serializable {
        private static final long serialVersionUID = mark();
        int value;

        private static long mark() {
            serialInitializations++;
            return 23;
        }
    }

    enum Signal {
        HOT { @Override int id() { return 8; } },
        COLD;

        Signal() { enumInitializations++; }
        int id() { return 9; }
    }

    public static class Generate {
        public static void main(String[] args) throws Exception {
            char[] mixed = new char[70003];
            Arrays.fill(mixed, 'x');
            mixed[1023] = 0;
            mixed[1024] = 'Ω';
            mixed[2044] = 0xd83d;
            mixed[2045] = 0xde00;
            mixed[4092] = 0xd800;
            mixed[4093] = '!';
            mixed[70002] = 0xfffe;
            String longMixed = new String(mixed);
            String longLimit = repeated(65536, 'l');
            try (ObjectOutputStream out = new ObjectOutputStream(new FileOutputStream(args[0]))) {
                Object[] first = {Plain.class, Serial.class, Signal.class, Object.class, int.class,
                        void.class, String.class, Integer.class, Class.class, Signal[][].class,
                        int[].class, Plain.class, Signal.HOT, Signal.COLD, Signal.HOT,
                        java.util.concurrent.TimeUnit.SECONDS, Signal.HOT.name(), repeated(65535, 's'), longLimit,
                        repeated(22000, '\u0800'), longMixed, longMixed};
                for (Object item : first) out.writeObject(item);
                out.reset();
                out.writeObject(longMixed);
                out.writeObject(Signal.HOT);
                out.reset();
                out.writeObject(longLimit);
                out.writeObject(longLimit);
                out.writeObject(Signal.COLD);
                out.writeObject(Signal.COLD);
            }
        }

        private static String repeated(int count, char unit) {
            char[] chars = new char[count];
            Arrays.fill(chars, unit);
            return new String(chars);
        }
    }

    public static void main(String[] args) throws Exception {
        try (ObjectInputStream in = new ObjectInputStream(
                ObjectStreamValuesProbe.class.getResourceAsStream("/values.bin"))) {
            Object plain = in.readObject();
            Object serial = in.readObject();
            Object signalClass = in.readObject();
            System.out.println("classes=" + (plain == Plain.class) + "/" + (serial == Serial.class)
                    + "/" + (signalClass == Signal.class) + "/" + plainInitializations + "/"
                    + serialInitializations + "/" + enumInitializations);
            System.out.println("platform=" + (in.readObject() == Object.class) + "/"
                    + (in.readObject() == int.class) + "/" + (in.readObject() == void.class) + "/"
                    + (in.readObject() == String.class) + "/" + (in.readObject() == Integer.class)
                    + "/" + (in.readObject() == Class.class));
            Class<?> enumArray = (Class<?>) in.readObject();
            System.out.println("array-class=" + enumArray.getName() + "/"
                    + (enumArray.getComponentType().getComponentType() == signalClass)
                    + "/" + (in.readObject() == int[].class) + "/" + (in.readObject() == plain));
            Signal hot = (Signal) in.readObject();
            Signal cold = (Signal) in.readObject();
            System.out.println("enums=" + (hot == Signal.HOT) + "/" + (cold == Signal.COLD)
                    + "/" + (hot == in.readObject()) + "/" + hot.id() + "/" + cold.id()
                    + "/" + enumInitializations + "/" + (in.readObject() == java.util.concurrent.TimeUnit.SECONDS)
                    + "/" + hot.name().equals(in.readObject()));

            String shortLimit = (String) in.readObject();
            String longLimit = (String) in.readObject();
            String threeBytes = (String) in.readObject();
            System.out.println("lengths=" + shortLimit.length() + "/" + longLimit.length() + "/"
                    + threeBytes.length() + "/" + (int) threeBytes.charAt(21999));
            String mixed = (String) in.readObject();
            System.out.println("mixed=" + mixed.length() + "/" + mixed.hashCode() + "/"
                    + (int) mixed.charAt(1023) + "/" + (int) mixed.charAt(1024)
                    + "/" + mixed.codePointAt(2044) + "/" + (int) mixed.charAt(4092)
                    + "/" + (int) mixed.charAt(70002));
            Object repeated = in.readObject();
            Object fresh = in.readObject();
            System.out.println("string-handles=" + (mixed == repeated) + "/" + (mixed != fresh)
                    + "/" + mixed.equals(fresh) + "/" + (in.readObject() == hot));
            System.out.println("unshared-string=" + ((String) in.readUnshared()).length());
            unsharedError(in);
            System.out.println("unshared-enum=" + (in.readUnshared() == cold));
            unsharedError(in);
        }

        for (int mode = 0; mode < 11; mode++) {
            try {
                String value = (String) malformed(mode).readObject();
                System.out.println(mode + "/length=" + value.length());
            } catch (Exception expected) {
                Throwable cause = expected.getCause();
                System.out.println(mode + "/" + expected.getClass().getName() + "/"
                        + expected.getMessage() + (cause == null ? "" : "/" + cause.getClass().getName()));
            }
        }
    }

    private static void unsharedError(ObjectInputStream in) throws Exception {
        try {
            in.readObject();
        } catch (InvalidObjectException expected) {
            System.out.println(expected.getMessage());
        }
    }

    private static ObjectInputStream malformed(int mode) throws Exception {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        DataOutputStream out = new DataOutputStream(bytes);
        out.writeShort(0xaced);
        out.writeShort(5);
        if (mode < 4) {
            out.writeByte(0x7c);
            out.writeLong(mode == 0 ? -1L : mode == 1 ? Long.MAX_VALUE : mode == 2 ? 3 : 2);
            if (mode >= 2) {
                out.writeByte(0xe0);
                out.writeByte(mode == 2 ? 'a' : 0x80);
            }
            if (mode == 2) out.writeByte(0x80);
        } else {
            out.writeByte(mode >= 8 && mode <= 9 ? 0x76 : 0x7e);
            String name = mode == 7 ? Plain.class.getName() : mode == 8 ? "java.lang.String"
                    : mode == 9 ? "MissingSerializedClass" : Signal.class.getName();
            int flags = mode == 7 || mode == 9 ? 0 : mode == 8 ? 2 : 18;
            out.writeByte(0x72);
            out.writeUTF(name);
            out.writeLong(mode == 5 || mode == 8 ? 1 : 0);
            out.writeByte(flags);
            out.writeShort(mode == 6 ? 1 : 0);
            out.writeByte(0x78);
            out.writeByte(0x70);
            if (mode == 4) {
                out.writeByte(0x74);
                out.writeUTF("ABSENT");
            } else if (mode == 10) {
                out.writeByte(0x70);
            }
        }
        return new ObjectInputStream(new ByteArrayInputStream(bytes.toByteArray()));
    }
}
