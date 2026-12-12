public class BootTraceProbe {
    static {
        report(new Exception("initialization"));
    }

    public static class Library {
        public static void lookup(String name) {
            try {
                Class.forName(name);
            } catch (ClassNotFoundException failure) {
                report(failure);
            }
        }
    }

    static void report(Throwable failure) {
        System.out.println(failure);
        for (StackTraceElement frame : failure.getStackTrace()) {
            System.out.println(frame + " | " + frame.getClassLoaderName());
        }
    }

    public static void main(String[] args) throws Exception {
        try {
            Class.forName("absent.Application");
        } catch (ClassNotFoundException failure) {
            report(failure);
        }
        Library.lookup("absent.Library");
        try (java.io.InputStream resource = BootTraceProbe.class.getResourceAsStream("/resource.txt")) {
            System.out.println(resource == null ? "absent" : new String(resource.readAllBytes(), java.nio.charset.StandardCharsets.UTF_8));
        }
        try {
            ClassLoader.getSystemClassLoader().loadClass(Library.class.getName());
        } catch (ClassNotFoundException failure) {
            report(failure);
        }
        throw new Exception("uncaught");
    }
}
