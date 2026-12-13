package versions;

import java.io.InputStream;

class Future {
    static int value = 42;
    static { System.out.println("initialized future"); }
}

class Child extends Future {}

class Signature {
    public static void main(String[] args) { System.out.println("started signature"); }
    public Future[] unused() { return null; }
}

public class ClassVersionProbe extends ClassLoader {
    static void report(UnsupportedClassVersionError error) {
        System.out.println(error + " cause=" + error.getCause());
    }

    void define(String name, byte[] bytes, int length, int major, int minor) {
        bytes[4] = (byte)(minor >>> 8);
        bytes[5] = (byte)minor;
        bytes[6] = (byte)(major >>> 8);
        bytes[7] = (byte)major;
        try { System.out.println(defineClass(name, bytes, 0, length).getName()); }
        catch (UnsupportedClassVersionError error) { report(error); }
    }

    public static void main(String[] args) throws Exception {
        System.out.println("started");
        if (args.length == 0) return;
        int major = Integer.parseInt(args[0]) + 44;
        String name = args[1];
        for (int i = 0; i < 2; i++) {
            try { System.out.println(Future.class); }
            catch (UnsupportedClassVersionError error) { report(error); }
            try { System.out.println(Future.value); }
            catch (UnsupportedClassVersionError error) { report(error); }
            try { new Child(); }
            catch (UnsupportedClassVersionError error) { report(error); }
            try { Class.forName(name); }
            catch (UnsupportedClassVersionError error) { report(error); }
            try { ClassVersionProbe.class.getClassLoader().loadClass(name); }
            catch (UnsupportedClassVersionError error) { report(error); }
            try { Signature.class.getDeclaredMethods(); }
            catch (UnsupportedClassVersionError error) { report(error); }
        }
        try (InputStream in = ClassVersionProbe.class.getResourceAsStream("original.bin")) {
            byte[] bytes = new byte[8192];
            int n = 0;
            int count;
            while ((count = in.read(bytes, n, bytes.length - n)) > 0) n += count;
            new ClassVersionProbe().define(name, bytes, n, 70, 0);
            new ClassVersionProbe().define(null, bytes, n, 70, 0);
            new ClassVersionProbe().define(name, bytes, n, 44, 0);
            new ClassVersionProbe().define(name, bytes, n, major, 1);
            new ClassVersionProbe().define(name, bytes, n, major, 65535);
            new ClassVersionProbe().define(name, bytes, n, major - 1, 65535);
            new ClassVersionProbe().define(name, bytes, n, 52, 1);
        }
    }
}
