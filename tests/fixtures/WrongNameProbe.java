package mismatch;

class Expected {
    static int value = 42;
}

class Actual {
    static { System.out.println("initialized actual"); }
}

class Child extends Expected {}

public class WrongNameProbe extends ClassLoader {
    static void show(NoClassDefFoundError error) {
        System.out.println(error + " cause=" + error.getCause());
    }

    public static void main(String[] args) throws Exception {
        System.out.println("started");
        for (int i = 0; i < 2; i++) {
            try { System.out.println(Expected.class); }
            catch (NoClassDefFoundError error) { show(error); }
            try { System.out.println(Expected.value); }
            catch (NoClassDefFoundError error) { show(error); }
            try { new Child(); }
            catch (NoClassDefFoundError error) { show(error); }
            try { Class.forName("mismatch.Expected"); }
            catch (NoClassDefFoundError error) { show(error); }
            try { WrongNameProbe.class.getClassLoader().loadClass(args[0]); }
            catch (NoClassDefFoundError error) { show(error); }
        }
        try (java.io.InputStream input = WrongNameProbe.class.getResourceAsStream("Actual.class")) {
            java.io.ByteArrayOutputStream bytes = new java.io.ByteArrayOutputStream();
            int next;
            while ((next = input.read()) != -1) bytes.write(next);
            try { new WrongNameProbe().defineClass("mismatch.Expected", bytes.toByteArray(), 0, bytes.size()); }
            catch (NoClassDefFoundError error) { show(error); }
        }
        Class.forName("mismatch.Actual");
    }
}
