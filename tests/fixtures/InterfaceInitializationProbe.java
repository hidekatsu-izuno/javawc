public class InterfaceInitializationProbe {
    static int mark(String name) {
        System.out.println(name);
        return 1;
    }
    interface Root {
        int value = mark("root");
        default void root() {}
    }
    interface Left extends Root {
        int value = mark("left");
        private void privateMethod() {}
    }
    interface Right extends Root {
        int value = mark("right");
        static void staticMethod() {}
    }
    interface Both extends Left, Right {
        int value = mark("both");
        default void both() {}
    }
    interface Broken {
        int value = fail();
        default void broken() {}
    }
    interface Later {
        int value = mark("later");
        default void later() {}
    }
    static class Parent implements Both, Broken, Later {
        static int value = mark("parent");
    }
    static class Child extends Parent {
        static int value = mark("child");
    }
    static int fail() {
        throw new IllegalArgumentException("failure");
    }
    static int read(int i) {
        switch (i) {
            case 0: case 1: return Child.value;
            case 2: return Parent.value;
            default: return Broken.value;
        }
    }
    public static void main(String[] args) {
        for (int i = 0; i < 4; i++) {
            try {
                System.out.println(read(i));
            } catch (Throwable t) {
                for (; t != null; t = t.getCause()) {
                    System.out.println(t);
                    for (StackTraceElement frame : t.getStackTrace()) {
                        System.out.println(frame);
                    }
                }
            }
        }
        System.out.println(Left.value + Right.value + Later.value);
    }
}
