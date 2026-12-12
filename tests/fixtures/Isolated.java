import java.net.*;
public class Isolated {
    public static class Payload implements Runnable {
        static { System.out.println("initialized"); }
        public void run() { System.out.println("payload ran"); }
    }
    public static void main(String[] args) throws Exception {
        URL root = new URL(Isolated.class.getResource("Isolated.class"), "./");
        try (URLClassLoader loader = URLClassLoader.newInstance(new URL[]{root}, null)) {
            Class<?> c = loader.loadClass("Isolated$Payload");
            System.out.println(c.getClassLoader()==loader);
            System.out.println(c==Payload.class);
            System.out.println(c==loader.loadClass("Isolated$Payload"));
            Runnable r = (Runnable)c.getDeclaredConstructor().newInstance();
            r.run();
        }
    }
}
