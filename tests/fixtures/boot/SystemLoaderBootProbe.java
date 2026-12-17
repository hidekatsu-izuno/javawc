public class SystemLoaderBootProbe {
    public static void main(String[] args) throws Exception {
        ClassLoader system = ClassLoader.getSystemClassLoader();
        System.out.println("main-property=" + System.getProperty("java.system.class.loader"));
        ClassLoader child = SystemLoaderBootProbe.class.getClassLoader();
        System.out.println(system.getClass().getName());
        System.out.println(child == Thread.currentThread().getContextClassLoader());
        System.out.println(child.getParent() == system);
        System.out.println(child.getParent() == system.getParent());
        System.out.println(ClassLoader.getSystemResourceAsStream("alias").read());
        System.out.println(child.getResourceAsStream("child.bin").read());
        System.out.println(ClassLoader.getSystemResource("child.bin") == null);
    }
}
