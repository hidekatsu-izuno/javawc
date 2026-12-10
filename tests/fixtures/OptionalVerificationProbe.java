// Build variants that omit Source, Target, or both from the archive.
public final class OptionalVerificationProbe {
    public interface Target {}
    public interface Source extends Target {}

    private static class Parent {
        static {
            System.out.println("parent initialized");
        }

        Parent(Target argument) {
            System.out.println("parent body");
        }
    }

    private static final class Child extends Parent {
        static {
            System.out.println("child initialized");
        }

        Child(Source argument) {
            super(argument);
            System.out.println("child body");
        }
    }

    private static void load(boolean initialize) {
        try {
            Class<?> type = Class.forName(
                    "OptionalVerificationProbe$Child", initialize, OptionalVerificationProbe.class.getClassLoader());
            System.out.println("lookup " + initialize + " " + type.getName());
        } catch (ClassNotFoundException | LinkageError error) {
            System.out.println("lookup " + initialize + " " + error);
        }
    }

    public static void main(String[] args) {
        load(false);
        load(true);
        try {
            new Child(null);
            System.out.println("constructed child");
        } catch (LinkageError error) {
            System.out.println("construct child " + error);
        }
        load(false);
        new Parent(null);
        System.out.println("constructed parent");
    }
}
