import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.lang.reflect.Field;
import java.util.Base64;

public class PlatformSignatureProbe {
    static void dump(Class<?> owner, String field) throws Exception {
        if (field != null) {
            Field f = owner.getDeclaredField(field);
            System.out.println(f.toGenericString());
            System.out.println(f.getGenericType().getTypeName());
            System.out.println(f.getAnnotatedType().getType().getTypeName());
        }
        String resource = owner.getName().replace('.', '/') + ".class";
        try (InputStream in = ClassLoader.getSystemResourceAsStream(resource)) {
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            byte[] buffer = new byte[4096];
            for (int n; (n = in.read(buffer)) != -1;) out.write(buffer, 0, n);
            System.out.println("bytes " + field + " " + Base64.getEncoder().encodeToString(out.toByteArray()));
        }
    }

    public static void main(String[] args) throws Exception {
        dump(ClassLoader.class, null);
        for (Class<?> wrapper : new Class<?>[]{Boolean.class, Byte.class, Character.class,
                Double.class, Float.class, Integer.class, Long.class, Short.class, Void.class}) {
            dump(wrapper, "TYPE");
        }
        dump(String.class, "CASE_INSENSITIVE_ORDER");
        dump(java.time.ZoneId.class, "SHORT_IDS");
    }
}
