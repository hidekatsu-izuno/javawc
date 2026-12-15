import java.util.*;
import java.util.spi.ResourceBundleControlProvider;

public class ExtensionProbe {
    public static class Local implements ResourceBundleControlProvider {
        public ResourceBundle.Control getControl(String name) {
            throw new AssertionError("application provider selected");
        }
    }
    public static class Words extends ListResourceBundle {
        protected Object[][] getContents() { return new Object[][] {{"key", "class"}}; }
    }
    public static void main(String[] args) throws Exception {
        ClassLoader system = ClassLoader.getSystemClassLoader();
        ClassLoader parent = system.getParent();
        System.out.println(sample.Choice.source());
        System.out.println(sample.Choice.seesChild());
        System.out.println(sample.Choice.class.getClassLoader() == parent);
        System.out.println(parent.loadClass("sample.Choice") == sample.Choice.class);
        System.out.println(parent.getResourceAsStream("shared.txt").read());
        System.out.println(system.getResourceAsStream("shared.txt").read());
        System.out.println(parent.getResource("child.txt") == null);
        System.out.println(Collections.list(parent.getResources("shared.txt")).size());
        System.out.println(Collections.list(system.getResources("shared.txt")).size());
        System.out.println(parent.getResource("sample/Choice.class") != null);
        try {
            parent.loadClass("ExtensionProbe");
            throw new AssertionError("visible child");
        } catch (ClassNotFoundException expected) { System.out.println("isolated"); }
        for (ResourceBundleControlProvider p : ServiceLoader.loadInstalled(ResourceBundleControlProvider.class))
            System.out.println("installed " + p.getClass().getName());
        for (ResourceBundleControlProvider p : ServiceLoader.load(ResourceBundleControlProvider.class))
            System.out.println("visible " + p.getClass().getName());
        System.out.println(ResourceBundle.getBundle("ExtensionProbe$Words", Locale.ROOT).getString("key"));
    }
}
