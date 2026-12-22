package fixture;

// Object descriptors force the linker to follow the bodies to discover the
// next receiver. The parent getter must remain reachable through its subclass.
public final class PageGetterRoot {
    public Object getChild() { return new Child(); }
    private final Next stored = new Next();
    public Next getStored() { return stored; }

    private boolean alternate;
    private final StoredHolder holder = new StoredHolder();
    public void setAlternate(boolean value) { alternate = value; }
    public Object getChoice() { return alternate ? new First() : new Second(); }
    public Object getHolder() {
        if (alternate) return new FreshHolder();
        return holder;
    }
    public static final class First {
        public String getDescription() { return "first"; }
    }
    public static final class Second {
        public String getDescription() { return "second"; }
    }
    public static final class StoredHolder {
        public Object getItem() { return new StoredItem(); }
    }
    public static final class FreshHolder {
        public Object getItem() { return new FreshItem(); }
    }
    public static final class StoredItem {
        public String getDescription() { return "stored"; }
    }
    public static final class FreshItem {
        public String getDescription() { return "fresh"; }
    }

    public static class Storage {
        Object item;
    }
    public static final class Derived extends Storage {}
    public static final class Shadow extends Storage {
        Object item = new Shadowed();
    }
    public static final class Shadowed {
        public String getLocation() { return "shadow"; }
    }
    public static final class Inherited {
        public String getLocation() { return "inherited"; }
    }
    public static final class Global {
        public String getLocation() { return "global"; }
    }
    private static final Object shared = new Global();
    private final Derived derived = new Derived();
    private final Shadow shadow = new Shadow();
    private Object cycle;
    public PageGetterRoot() {
        derived.item = new Inherited();
        cycle = ((Storage) derived).item;
        derived.item = cycle;
    }
    public Object getInherited() { return ((Storage) derived).item; }
    public Object getShadow() { return shadow.item; }
    public Object getGlobal() { return shared; }

    public Object getBuilt() {
        Object value = Maker.produce(alternate);
        return value;
    }
    static final class Maker {
        static Object produce(boolean alternate) {
            Object answer;
            switch (alternate ? 19 : 3) {
                case 3: answer = new Left(); break;
                case 19: answer = new Right(); break;
                default: throw new IllegalStateException();
            }
            return answer;
        }
    }
    public static final class Left {
        public String getSide() { return "left"; }
    }
    public static final class Right {
        public String getSide() { return "right"; }
    }

    public Object[] getRows() {
        java.util.Map<String, Object> map = new java.util.HashMap<>();
        map.put("key", "map");
        map.put("value", 23);
        return new Object[]{new Child(), map, new java.util.AbstractMap.SimpleEntry<>("entry", 42)};
    }

    public static class Parent {
        public long getRank() { return 12345678901L; }
        public String getKey() { return "bean"; }
        public String getName() { return "child"; }
        public int getValue() { return 17; }
    }

    public static final class Child extends Parent {
        public boolean isActive() { return true; }
        public Object getNext() { return new Next(); }
    }

    public static final class Next {
        private String label = "initial";
        public String getLabel() { return label; }
        public void setLabel(String value) { label = value; }
        public String getName() { return "next"; }
    }
}
