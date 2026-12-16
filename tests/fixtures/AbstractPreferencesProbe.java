import java.util.*;
import java.util.prefs.*;

public class AbstractPreferencesProbe extends AbstractPreferences {
    private final Map<String,String> map = new TreeMap<>();
    private final Set<String> children = new TreeSet<>();
    private int flushes;
    private int syncs;

    AbstractPreferencesProbe(AbstractPreferencesProbe parent, String name) {
        super(parent, name);
        if (lock == null) throw new AssertionError();
        newNode = parent != null && parent.children.add(name);
    }

    protected String getSpi(String key) {
        if ("broken".equals(key)) throw new IllegalStateException();
        return map.get(key);
    }
    protected void putSpi(String key, String value) { map.put(key, value); }
    protected void removeSpi(String key) { map.remove(key); }
    protected void removeNodeSpi() { ((AbstractPreferencesProbe)parent()).children.remove(name()); }
    protected AbstractPreferences childSpi(String name) { return new AbstractPreferencesProbe(this, name); }
    protected String[] keysSpi() { return map.keySet().toArray(new String[0]); }
    protected String[] childrenNamesSpi() { return children.toArray(new String[0]); }
    protected void syncSpi() { syncs++; }
    protected void flushSpi() { flushes++; }

    public static void main(String[] args) throws Exception {
        AbstractPreferencesProbe r = new AbstractPreferencesProbe(null, "");
        r.children.add("stored");
        System.out.println(r + " " + r.isUserNode());
        System.out.println(r.nodeExists("stored") + " " + r.nodeExists("missing"));
        System.out.println(r.getChild("stored") + " " + r.getChild("missing"));
        System.out.println(r.cachedChildren().length);
        AbstractPreferencesProbe leaf = (AbstractPreferencesProbe) r.node("app/leaf");
        System.out.println(leaf.absolutePath() + " " + (leaf.node("/") == r));
        System.out.println(leaf.node("/app/leaf") == leaf);
        System.out.println(Arrays.toString(r.childrenNames()) + " " + r.cachedChildren().length);
        leaf.putInt("x", 42);
        leaf.put("y", "hello");
        System.out.println(leaf.getInt("x", 0) + " " + leaf.get("broken", "fallback"));
        System.out.println(leaf.map);
        leaf.clear();
        System.out.println(leaf.map);
        r.flush();
        r.sync();
        r.node("app").removeNode();
        leaf.flush();
        System.out.println(leaf.isRemoved() + " " + leaf.flushes + " " + leaf.syncs);
        System.out.println(Arrays.toString(r.childrenNames()));
        for (String name : new String[]{"", "a/b"}) {
            try { new AbstractPreferencesProbe(r, name); }
            catch (IllegalArgumentException e) { System.out.println(e.getClass().getName()); }
        }
    }
}
