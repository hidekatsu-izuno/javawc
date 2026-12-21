package fixture;

// Object descriptors force the linker to follow the bodies to discover the
// next receiver. The parent getter must remain reachable through its subclass.
public final class PageGetterRoot {
    public Object getChild() { return new Child(); }

    public static class Parent {
        public String getName() { return "child"; }
        public int getValue() { return 17; }
    }

    public static final class Child extends Parent {
        public boolean isActive() { return true; }
        public Object getNext() { return new Next(); }
    }

    public static final class Next {
        public String getName() { return "next"; }
    }
}
