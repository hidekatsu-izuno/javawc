package test;
import api.Access;
import java.util.*;

public class ModuleBundleProbe {
    public static void main(String[] args) {
        Locale.setDefault(Locale.FRANCE);
        Module lib = Access.class.getModule();
        Module app = ModuleBundleProbe.class.getModule();
        for (String pkg : new String[]{"opened", "shared", "api", "secret"}) {
            for (String kind : new String[]{"Words", "Text"}) {
                String base = pkg + "." + kind;
                try {
                    ResourceBundle implicit = ResourceBundle.getBundle(base);
                    System.out.println("implicit " + base + " " + implicit.getString("base")
                            + " " + implicit.getLocale());
                } catch (MissingResourceException e) {
                    System.out.println("implicit missing " + base);
                }
                try {
                    ResourceBundle loaded = ResourceBundle.getBundle(base, Locale.FRANCE, Access.class.getClassLoader());
                    System.out.println("loader " + base + " " + loaded.getString("base"));
                } catch (MissingResourceException e) {
                    System.out.println("loader missing " + base);
                }
                ResourceBundle own = Access.own(base);
                System.out.println(base + " own " + own.getString("base") + " " + own.getString("lang"));
                try {
                    ResourceBundle other = ResourceBundle.getBundle(base, Locale.FRANCE, lib);
                    System.out.println("other " + other.getString("base") + " " + other.getLocale()
                            + " " + (own == other) + " " + (other == ResourceBundle.getBundle(base, lib)));
                    ResourceBundle.clearCache();
                    System.out.println("clear " + (other == ResourceBundle.getBundle(base, lib))
                            + " " + (own == Access.own(base)));
                } catch (MissingResourceException e) {
                    System.out.println("missing " + e.getClassName());
                }
            }
        }
        ClassLoader loader = ModuleBundleProbe.class.getClassLoader();
        for (Module target : new Module[]{lib, app, Object.class.getModule(), loader.getUnnamedModule()}) {
            for (String base : new String[]{"opened.Text", "test.Text", "shared.Words", "shared.Text"}) {
                String label = "via " + target.getName() + " " + base;
                try {
                    System.out.println(label + " " + ResourceBundle.getBundle(base, target).getString("base"));
                } catch (MissingResourceException e) {
                    System.out.println(label + " missing");
                }
            }
        }
        ResourceBundle local = ResourceBundle.getBundle("test.Text", app);
        System.out.println("same loader " + (ResourceBundle.getBundle("test.Text", Locale.FRANCE, loader) == local));
        Access.clear();
        System.out.println("lib clear " + (local == ResourceBundle.getBundle("test.Text", app)));
        ResourceBundle.clearCache(loader);
        System.out.println("loader clear " + (local == ResourceBundle.getBundle("test.Text", app)));
        try {
            ResourceBundle.getBundle("test.Text", (Module) null);
        } catch (NullPointerException expected) {
            System.out.println("null module");
        }
    }
}
