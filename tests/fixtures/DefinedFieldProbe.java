import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.lang.reflect.Field;

public final class DefinedFieldProbe {
    public static int initialized;
    public static boolean failInitialization;

    public interface Shared {
        int CODE = 103;
    }

    private static final class Loader extends ClassLoader {
        Class<?> define(String name) throws Exception {
            try (InputStream input = DefinedFieldProbe.class.getResourceAsStream("/" + name + ".bin")) {
                ByteArrayOutputStream data = new ByteArrayOutputStream();
                byte[] buffer = new byte[4096];
                int count;
                while ((count = input.read(buffer)) != -1) data.write(buffer, 0, count);
                byte[] bytes = data.toByteArray();
                return defineClass(name, bytes, 0, bytes.length);
            }
        }
    }

    private static String names(Field[] fields) {
        String[] names = new String[fields.length];
        for (int i = 0; i < names.length; i++) {
            String name = fields[i].getName();
            int j = i;
            while (j > 0 && names[j - 1].compareTo(name) > 0) {
                names[j] = names[j - 1];
                j--;
            }
            names[j] = name;
        }
        StringBuilder result = new StringBuilder();
        for (String name : names) result.append(name).append(' ');
        return result.toString();
    }

    public static void main(String[] args) throws Exception {
        Loader loader = new Loader();
        Class<?> parent = loader.define("DefinedFieldParent");
        Class<?> type = loader.define("DefinedFieldModule");
        Loader secondLoader = new Loader();
        secondLoader.define("DefinedFieldParent");
        Class<?> other = secondLoader.define("DefinedFieldModule");

        Field field = type.getField("marker");
        Field base = parent.getField("marker");
        Field inherited = type.getField("inherited");
        Field self = type.getField("self");
        System.out.println("declared:" + names(type.getDeclaredFields()));
        System.out.println("public:" + names(type.getFields()));
        Field constant = type.getField("CODE");
        System.out.println("interface:" + (constant.getDeclaringClass() == Shared.class)
                + ":" + constant.getInt(null));
        System.out.println("metadata:" + (inherited.getDeclaringClass() == parent)
                + ":" + (self.getType() == type) + ":" + field.getModifiers()
                + ":" + field.equals(type.getDeclaredField("marker"))
                + ":" + field.equals(other.getField("marker")));
        System.out.println("hash:" + (field.hashCode() == (type.getName().hashCode() ^ "marker".hashCode())));
        try {
            type.getDeclaredField("inherited");
            throw new AssertionError();
        } catch (NoSuchFieldException expected) {
            System.out.println("missing:" + expected.getMessage());
        }

        Field staticField = type.getField("staticValue");
        System.out.println("before read:" + initialized);
        System.out.println("static:" + staticField.getInt(null) + ":" + initialized);
        staticField.setByte(new Object(), (byte) 33);
        System.out.println("static updated:" + staticField.get(null));
        Object object = type.getConstructor().newInstance();
        System.out.println("stored:" + field.getInt(object) + ":" + base.getLong(object)
                + ":" + inherited.get(object) + ":" + type.getField("small").getDouble(object));
        field.set(object, Short.valueOf((short) 29));
        base.setInt(object, 41);
        inherited.setInt(object, 43);
        type.getField("letter").setChar(object, '水');
        type.getField("floating").setFloat(object, Float.intBitsToFloat(0x80000000));
        type.getField("wide").setFloat(object, 7.5f);
        type.getField("flag").setBoolean(object, true);
        self.set(object, object);
        type.getField("labels").set(object, new String[] {"read"});
        System.out.println("mutated:" + type.getMethod("values").invoke(object)
                + ":" + parent.getMethod("parentValues").invoke(object));

        Field secret = type.getDeclaredField("secret");
        try {
            secret.getInt(object);
            throw new AssertionError();
        } catch (IllegalAccessException expected) {
            System.out.println("private");
        }
        secret.setAccessible(true);
        secret.setShort(object, (short) 37);
        System.out.println("override:" + secret.getInt(object) + ":" + type.getMethod("values").invoke(object));
        try {
            type.getField("READ_ONLY").setLong(null, 1);
            throw new AssertionError();
        } catch (IllegalAccessException expected) {
            System.out.println("static final");
        }
        try {
            type.getField("READ_ONLY").setDouble(null, 1.0);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println("incompatible static final");
        }
        try {
            field.getInt(null);
            throw new AssertionError();
        } catch (NullPointerException expected) {
            System.out.println("null receiver");
        }
        try {
            field.getInt(other.getConstructor().newInstance());
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println("foreign receiver");
        }
        try {
            self.set(object, other.getConstructor().newInstance());
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println("foreign value");
        }
        try {
            inherited.getInt(object);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println("narrowing read");
        }
        try {
            field.setLong(object, 1);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println("narrowing write");
        }
        System.out.println("separate static state:" + staticField.getInt(null)
                + ":" + other.getField("staticValue").getInt(null));
        Loader failingLoader = new Loader();
        failingLoader.define("DefinedFieldParent");
        Field failing = failingLoader.define("DefinedFieldModule").getField("staticValue");
        failInitialization = true;
        try {
            failing.getInt(null);
            throw new AssertionError();
        } catch (ExceptionInInitializerError expected) {
            System.out.println("failed initialization:" + expected.getCause().getMessage());
        }
        try {
            failing.getInt(null);
            throw new AssertionError();
        } catch (NoClassDefFoundError expected) {
            System.out.println("failed initialization again");
        }
    }
}
