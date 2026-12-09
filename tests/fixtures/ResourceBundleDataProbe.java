import java.util.Enumeration;
import java.util.HashSet;
import java.util.ListResourceBundle;
import java.util.MissingResourceException;
import java.util.NoSuchElementException;
import java.util.ResourceBundle;
import java.util.Set;

public class ResourceBundleDataProbe {
    static class Data extends ListResourceBundle {
        final Object[][] entries;
        int loads;

        Data(ResourceBundle fallback, Object[][] entries) {
            setParent(fallback);
            this.entries = entries;
        }

        @Override protected Object[][] getContents() {
            loads++;
            return entries;
        }
    }

    static class Direct extends ResourceBundle {
        Direct(ResourceBundle fallback) {
            parent = fallback;
        }

        @Override protected Object handleGetObject(String key) {
            return "direct".equals(key) ? "listed entry" : null;
        }

        @Override public Enumeration<String> getKeys() {
            return new Enumeration<String>() {
                int index;
                @Override public boolean hasMoreElements() { return index < 2; }
                @Override public String nextElement() { return index++ == 0 ? "direct" : "absent"; }
            };
        }
    }

    public static void main(String[] args) {
        String[] names = { "a", "b" };
        Data root = new Data(null, new Object[][] { { "root", "inherited" }, { "both", "parent" } });
        Data child = new Data(root, new Object[][] {
            { "both", "old" }, { "both", "child" }, { "names", names }, { "number", 42 }
        });
        System.out.println(child.loads + " " + root.loads);
        System.out.println(child.getString("both") + " " + child.getString("root"));
        System.out.println(child.getStringArray("names") == names);
        System.out.println(child.getObject("number"));
        System.out.println(child.loads + " " + root.loads);
        System.out.println(child.containsKey("both") + " " + child.containsKey("root") + " " + child.containsKey("absent"));
        Set<String> keys = child.keySet();
        System.out.println(keys.size() + " " + keys.remove("root") + " " + child.containsKey("root"));
        Enumeration<String> namesFromBundle = child.getKeys();
        Set<String> seen = new HashSet<>();
        int count = 0;
        while (namesFromBundle.hasMoreElements() && namesFromBundle.hasMoreElements()) {
            seen.add(namesFromBundle.nextElement());
            count++;
        }
        System.out.println(count + " " + seen.equals(child.keySet()));
        try { namesFromBundle.nextElement(); }
        catch (NoSuchElementException ex) { System.out.println("exhausted"); }
        try { child.getObject("absent"); }
        catch (MissingResourceException ex) {
            System.out.println(ex.getMessage() + " " + ex.getClassName() + " " + ex.getKey());
        }
        try { child.getString("names"); }
        catch (ClassCastException ex) { System.out.println("not a string"); }
        try { child.getObject(null); }
        catch (NullPointerException ex) { System.out.println("null key"); }
        Direct direct = new Direct(root);
        System.out.println(direct.getString("direct") + " " + direct.getString("root"));
        System.out.println(direct.containsKey("direct") + " " + direct.containsKey("root") + " " + direct.containsKey("absent"));
        System.out.println(direct.keySet().size());

        Object[][] repairable = { { "good", "first" }, { "bad", null } };
        Data invalid = new Data(null, repairable);
        try { invalid.getString("good"); }
        catch (NullPointerException ex) { System.out.println("null value"); }
        repairable[1][1] = "repaired";
        System.out.println(invalid.getString("bad") + " " + invalid.loads);
    }
}
