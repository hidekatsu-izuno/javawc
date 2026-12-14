package selection;

import java.util.jar.JarFile;

public class ManifestSelectionProbe {
    public static void main(String[] args) throws Exception {
        System.out.println("standard");
        inspect(args);
    }

    static void inspect(String[] args) throws Exception {
        System.out.println(ManifestSelectionProbe.class.getPackage().getImplementationTitle());
        for (String file : args) {
            try (JarFile jar = new JarFile(file)) {
                System.out.println(jar.getManifest().getMainAttributes().getValue("Main-Class"));
            }
        }
    }

    public static class Alternative {
        public static void main(String[] args) throws Exception {
            System.out.println("alternative");
            inspect(args);
        }
    }
}
