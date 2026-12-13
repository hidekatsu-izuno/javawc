package lookup;

import java.io.IOException;
import java.io.InputStream;
import java.lang.invoke.MethodHandles;
import java.net.URL;
import java.util.Enumeration;

public class LookupLoaderProbe {
    public static void main(String[] args) throws Exception {
        MethodHandles.Lookup lookup = MethodHandles.lookup();
        byte[] bytes;
        try (InputStream stream = LookupLoaderProbe.class.getResourceAsStream("payload.bin")) {
            bytes = stream.readAllBytes();
        }
        Class<?> named = lookup.defineClass(bytes);
        System.out.println(named.getName());
        lookup.ensureInitialized(named);
        Class<?> hidden = lookup.defineHiddenClass(bytes, true).lookupClass();
        System.out.println(hidden.isHidden());
        System.out.println(named.getClassLoader() == LookupLoaderProbe.class.getClassLoader());
        System.out.println(hidden.getClassLoader() == named.getClassLoader());
    }
}

class Payload {
    static {
        ClassLoader loader = Payload.class.getClassLoader();
        try (InputStream direct = loader.getResourceAsStream("lookup/marker.txt");
             InputStream relative = Payload.class.getResourceAsStream("marker.txt")) {
            System.out.println(direct == null ? -1 : direct.read());
            System.out.println(relative == null ? -1 : relative.read());
            System.out.println(loader == ClassLoader.getSystemClassLoader());
            try (InputStream system = ClassLoader.getSystemResourceAsStream("marker.txt")) {
                System.out.println(system == null ? -1 : system.read());
            }
            System.out.println(ClassLoader.getSystemResource("lookup/marker.txt") != null);
            ClassLoader platform = ClassLoader.getPlatformClassLoader();
            System.out.println(platform.getResource("marker.txt") == null);
            System.out.println(platform.getResource("java/lang/Object.class") != null);
            Enumeration<URL> urls = ClassLoader.getSystemResources("marker.txt");
            while (urls.hasMoreElements()) {
                try (InputStream input = urls.nextElement().openStream()) {
                    System.out.println(input.read());
                }
            }
        } catch (IOException error) {
            throw new ExceptionInInitializerError(error);
        }
    }
}
