import java.io.*;
import java.net.*;

public class UrlLoaderCloseProbe {
    public static class Payload {}
    public static class Another {}
    public static void main(String[] args) throws Exception {
        URL self = UrlLoaderCloseProbe.class.getResource("UrlLoaderCloseProbe.class");
        URL root = ((JarURLConnection) self.openConnection()).getJarFileURL();
        URLClassLoader loader = new URLClassLoader(new URL[] {root}, null);
        try (InputStream in = loader.getResourceAsStream("META-INF/MANIFEST.MF")) {
            System.out.println(in.read());
            Class<?> loaded = loader.loadClass("UrlLoaderCloseProbe$Payload");
            System.out.println(loaded.getClassLoader() == loader);
            System.out.println(loader.getClass().getName());
            System.out.println(loader.findResource("META-INF/MANIFEST.MF") != null);
            System.out.println(loader.loadClass("UrlLoaderCloseProbe$Another").getClassLoader() == loader);
            loader.close();
            try {
                System.out.println(in.read());
            } catch (IOException expected) {
                System.out.println("closed");
            }
            System.out.println(loader.loadClass(loaded.getName()) == loaded);
            System.out.println(loader.findResource("META-INF/MANIFEST.MF") == null);
            loader.close();
        }
    }
}
