import java.io.InputStream;
import java.lang.reflect.Constructor;
import java.lang.reflect.Field;

public final class DefinedRecordFieldProbe {
    private static final class Loader extends ClassLoader {
        Class<?> define(byte[] bytes) {
            return defineClass(null, bytes, 0, bytes.length);
        }
    }

    public static void main(String[] args) throws Exception {
        byte[] bytes;
        try (InputStream source = DefinedRecordFieldProbe.class.getResourceAsStream("/record.bin")) {
            bytes = source.readAllBytes();
        }
        Class<?> type = new Loader().define(bytes);
        Constructor<?> constructor = type.getDeclaredConstructor(int.class);
        constructor.setAccessible(true);
        Object record = constructor.newInstance(7);
        Field value = type.getDeclaredField("value");
        value.setAccessible(true);
        System.out.println(type.isRecord() + ":" + value.getInt(record));
        try {
            value.setInt(record, 8);
            throw new AssertionError("Expected the record component to remain final");
        } catch (IllegalAccessException expected) {
            System.out.println("final:" + value.getInt(record));
        }
    }
}

record DefinedFieldRecord(int value) {}
