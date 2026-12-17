import java.net.URL;
import java.net.URLClassLoader;

public class NamedLoaderValidationProbe {
    private static final class Local extends ClassLoader {
        Local(String name) {
            super(name, null);
        }
    }

    public static void main(String[] args) throws Exception {
        for (String name : new String[]{null, "", " ", "loader.example"}) {
            try {
                System.out.println(new Local(name).getName());
            } catch (IllegalArgumentException e) {
                System.out.println(e.getMessage());
            }
            try (URLClassLoader loader = new URLClassLoader(name, new URL[0], null)) {
                System.out.println(loader.getName());
            } catch (IllegalArgumentException e) {
                System.out.println(e.getMessage());
            }
        }
        // The superclass checks the name before URLClassPath checks the array.
        try {
            new URLClassLoader("", (URL[]) null, null);
        } catch (IllegalArgumentException e) {
            System.out.println(e.getMessage());
        }
    }
}
