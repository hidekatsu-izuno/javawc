package format;

import java.io.InputStream;

class Magic {}
class Child extends Magic {}
class Header {}
class Body {}
class Extra {}
class PoolSize {}
class Tag {}
class Slot {}
class Text {}

interface Valid<T> {
    int VALUE = 11;
    default int sum(long first, double second, long[][] arrays) {
        return (int) first + (int) second + arrays.length;
    }
    T get();
}

class Implementation implements Valid<String> {
    public String get() { return "bridge"; }
}

public class ClassFormatProbe extends ClassLoader {
    static void report(ClassFormatError error) {
        System.out.println(error + " cause=" + error.getCause());
    }

    static void define(String name, byte[] bytes, int length) {
        try {
            System.out.println(new ClassFormatProbe().defineClass(name, bytes, 0, length));
        } catch (ClassFormatError error) { report(error); }
    }

    public static void main(String[] args) throws Exception {
        System.out.println("started");
        if (args.length == 0) return;
        if (args[0].equals("virtual")) {
            for (String simple : new String[] {"Magic", "Header", "Body", "Extra", "PoolSize", "Tag", "Slot", "Text"}) {
                try (InputStream in = ClassFormatProbe.class.getResourceAsStream(simple + ".class")) {
                    int length = 0;
                    while (in.read() >= 0) length++;
                    if (length != (simple.equals("Header") ? 3 : 8)) throw new AssertionError(simple);
                }
            }
            System.out.println("virtual headers");
            return;
        }
        // Include a valid synthetic bridge, default method and category-2 parameters.
        java.util.function.Supplier<Implementation> factory = Implementation::new;
        Valid<String> valid = factory.get();
        System.out.println(Implementation[][].class.getName());
        System.out.println(valid.get() + valid.sum(Valid.VALUE, 3.0, new long[2][]));
        for (int i = 0; i < 2; i++) {
            try { System.out.println(Magic.class); }
            catch (ClassFormatError error) { report(error); }
            try { new Child(); }
            catch (ClassFormatError error) { report(error); }
        }
        for (String owner : new String[]{"format.StaticByte", "format.StaticText"}) {
            System.out.println(Class.forName(owner).getDeclaredField("value").get(null));
        }
        for (String simple : args) {
            String name = "format." + simple;
            try { System.out.println(Class.forName(name)); }
            catch (ClassFormatError error) { report(error); }
            try { System.out.println(ClassFormatProbe.class.getClassLoader().loadClass(name)); }
            catch (ClassFormatError error) { report(error); }
            try (InputStream in = ClassFormatProbe.class.getResourceAsStream(simple + ".bin")) {
                byte[] bytes = new byte[70000]; // Includes the 65,536-byte Code case.
                int n = 0;
                int count;
                while ((count = in.read(bytes, n, bytes.length - n)) > 0) n += count;
                define(name, bytes, n);
                define(null, bytes, n);
            }
        }
    }
}
