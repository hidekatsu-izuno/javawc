package plugins;

import java.io.InputStream;
import java.lang.invoke.MethodHandles;

public class DefinedPluginProbe {
    public static class Installed {
        public Installed(String value) { System.out.println("installed " + value); }
        public Installed() { System.out.println("installed"); }
    }

    public static void main(String[] args) throws Exception {
        // The compiler only sees the second implementation as a binary resource.
        String[] names = {"plugins.DefinedPluginProbe$Installed", "plugins.LatePlugin"};
        for (int pass = 0; pass < 2; pass++) {
            if (pass == 1) {
                try (InputStream bytes = DefinedPluginProbe.class.getResourceAsStream("late.bin")) {
                    MethodHandles.lookup().defineClass(bytes.readAllBytes());
                }
                System.out.println("defined");
            }
            for (String name : names) {
                try {
                    Class<?> type = Class.forName(name);
                    Object instance = type.getDeclaredConstructor().newInstance();
                    System.out.println(instance.getClass().getName());
                    type.getDeclaredConstructor(String.class).newInstance("pass " + pass);
                } catch (ClassNotFoundException ex) {
                    System.out.println("missing " + ex.getMessage());
                }
            }
        }
    }
}

class LatePlugin {
    static { System.out.println("late init"); }
    public LatePlugin(String value) { System.out.println("late " + value); }
    public LatePlugin() { System.out.println("late constructor"); }
}
