import java.awt.RenderingHints;
import java.awt.RenderingHints.Key;
import java.util.Collection;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.Set;
import static java.awt.RenderingHints.*;

public class RenderingHintsMapProbe {
    static final class Label extends Key {
        Label() { super(33); }
        public boolean isCompatibleValue(Object value) { return value instanceof String; }
        public String toString() { return "label"; }
    }

    static void queryKeys(RenderingHints hints) {
        System.out.println(hints.get(null) + ":" + hints.containsKey(null) + ":" + hints.remove(null));
        try {
            hints.get("not a key");
        } catch (ClassCastException expected) {
            System.out.println("bad get key");
        }
        try {
            hints.containsKey(42);
        } catch (ClassCastException expected) {
            System.out.println("bad contains key");
        }
        try {
            hints.remove(VALUE_TEXT_ANTIALIAS_ON);
        } catch (ClassCastException expected) {
            System.out.println("bad remove key");
        }
        try {
            hints.put(null, "value");
        } catch (NullPointerException expected) {
            System.out.println("null put key");
        }
        try {
            hints.put("key", "value");
        } catch (ClassCastException expected) {
            System.out.println("bad put key");
        }
    }

    static void views(RenderingHints hints) {
        Map<Object, Object> map = hints;
        Set<Object> keys = map.keySet();
        Collection<Object> values = hints.values();
        Set<Map.Entry<Object, Object>> entries = hints.entrySet();
        System.out.println(keys.size() + ":" + values.size() + ":" + entries.size());
        map.put(KEY_ANTIALIASING, VALUE_ANTIALIAS_ON);
        System.out.println(keys.contains(KEY_ANTIALIASING) + ":" + values.contains(VALUE_ANTIALIAS_ON));
        Map.Entry<Object, Object> entry = entries.iterator().next();
        System.out.println(entry.getKey() == KEY_ANTIALIASING);
        try {
            entry.setValue(VALUE_ANTIALIAS_OFF);
        } catch (UnsupportedOperationException expected) {
            System.out.println("read-only entry");
        }
        try {
            entries.clear();
        } catch (UnsupportedOperationException expected) {
            System.out.println("read-only entries");
        }
        System.out.println(map.get(KEY_ANTIALIASING));
        System.out.println(keys.remove(KEY_ANTIALIASING) + ":" + values.size() + ":" + entries.size());
        hints.put(KEY_DITHERING, VALUE_DITHER_DISABLE);
        System.out.println(values.remove(VALUE_DITHER_DISABLE) + ":" + map.isEmpty());
    }

    static void copies() {
        RenderingHints source = new RenderingHints(KEY_ANTIALIASING, VALUE_ANTIALIAS_OFF);
        RenderingHints copy = (RenderingHints) source.clone();
        System.out.println(source != copy && source.equals(copy) && copy.hashCode() == source.hashCode());
        System.out.println(copy.put(KEY_ANTIALIASING, VALUE_ANTIALIAS_ON));
        System.out.println(copy.equals(source) + ":" + source.get(KEY_ANTIALIASING));
        source.add(copy);
        System.out.println(source.equals(copy));
        copy.clear();
        System.out.println(source.size() + ":" + copy.size());
        Map<Key, Object> init = new HashMap<>();
        init.put(KEY_TEXT_LCD_CONTRAST, 150);
        RenderingHints other = new RenderingHints(init);
        System.out.println(other.equals(init) + ":" + init.equals(other));
        init.clear();
        System.out.println(other.containsValue(150) + ":" + other.size());
        System.out.println(other.remove(KEY_TEXT_LCD_CONTRAST));
        System.out.println(other.isEmpty());
    }

    static void validation() {
        Map<Object, Object> ordinary = new LinkedHashMap<>();
        ordinary.put(KEY_RENDERING, VALUE_RENDER_SPEED);
        ordinary.put(KEY_TEXT_ANTIALIASING, VALUE_ANTIALIAS_DEFAULT);
        RenderingHints target = new RenderingHints(null);
        try {
            target.putAll(ordinary);
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        System.out.println(target);
        Label label = new Label();
        target.put(label, "preferred");
        System.out.println(target.get(label));
        try {
            target.put(label, 1);
        } catch (IllegalArgumentException expected) {
            System.out.println(expected.getMessage());
        }
        // OpenJDK accepts the pair in the constructor, then trusts it on copy.
        RenderingHints raw = new RenderingHints(KEY_TEXT_LCD_CONTRAST, 251);
        target.putAll(raw);
        System.out.println(target.get(KEY_TEXT_LCD_CONTRAST));
        target.clear();
        target.add(raw);
        System.out.println(target.get(KEY_TEXT_LCD_CONTRAST));
    }

    public static void main(String[] args) {
        RenderingHints hints = new RenderingHints(null);
        queryKeys(hints);
        views(hints);
        copies();
        validation();
    }
}
