public class PlatformFrameProbe {
    static class Broken {
        static int value = fail();
        static int fail() { throw new IllegalArgumentException("broken"); }
    }

    public static void main(String[] args) throws ClassNotFoundException {
        try {
            Class.forName("PlatformFrameProbe$Broken");
        } catch (ExceptionInInitializerError failure) {
            String version = Object.class.getModule().getDescriptor().rawVersion().get();
            for (StackTraceElement frame : failure.getCause().getStackTrace()) {
                if (frame.getClassName().equals("java.lang.Class")) {
                    System.out.println(frame.getClassLoaderName());
                    System.out.println(frame.getModuleName());
                    System.out.println(version.equals(frame.getModuleVersion()));
                    System.out.println(frame.toString().contains("@"));
                }
            }
        }
        for (String version : new String[] {"12", "3", null}) {
            System.out.println(new StackTraceElement("loader", "module", version,
                    "example.Class", "method", "Class.java", 42));
        }
    }
}
