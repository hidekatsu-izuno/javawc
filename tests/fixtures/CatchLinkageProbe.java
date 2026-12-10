public class CatchLinkageProbe {
    private interface Action { String run() throws Exception; }

    private static void show(String label, Action action) {
        try {
            System.out.println(label + ":" + action.run());
        } catch (Throwable error) {
            Throwable cause = error.getCause();
            System.out.println(label + ":" + error.getClass().getSimpleName() + ":" + error.getMessage()
                    + ":" + (cause == null ? "-" : cause.getClass().getSimpleName()));
        }
    }

    public static void main(String[] args) {
        show("unrelated", () -> "works");
        show("literal", () -> Catcher.class.getName());
        show("load", () -> Class.forName("Catcher", false, CatchLinkageProbe.class.getClassLoader()).getName());
        
        show("name-null", () -> Catcher.class.getDeclaredMethod(null).getName());
        show("public-null", () -> Catcher.class.getMethod(null).getName());
        show("field-null", () -> Catcher.class.getDeclaredField(null).getName());
        show("public-field-null", () -> Catcher.class.getField(null).getName());
        show("field-missing", () -> Catcher.class.getDeclaredField("absent").getName());
        show("fields", () -> Integer.toString(Catcher.class.getDeclaredFields().length));
        show("constructors", () -> Integer.toString(Catcher.class.getDeclaredConstructors().length));
        show("interfaces", () -> Integer.toString(Catcher.class.getInterfaces().length));
        show("annotations", () -> Integer.toString(Catcher.class.getDeclaredAnnotations().length));
        show("inspect", () -> Catcher.class.getDeclaredMethod("normal").getName());
        show("init", () -> Class.forName("Catcher", true, CatchLinkageProbe.class.getClassLoader()).getName());
        show("normal", () -> Catcher.normal());
        show("catch-ok", () -> Catcher.tryCatch(0));
        show("catch-optional", () -> Catcher.tryCatch(1));
        show("catch-ordinary", () -> Catcher.tryCatch(2));
        show("retry", () -> Catcher.normal());
        show("child-load", () -> Class.forName("CatchChild", false, CatchLinkageProbe.class.getClassLoader()).getName());
        show("child-member", () -> CatchChild.class.getDeclaredMethod("own").getName());
        show("child-call", () -> CatchChild.own());
    }
}

class Catcher {
    static { System.out.println("initialized"); }
    static String normal() { return "normal"; }
    static String tryCatch(int kind) {
        try {
            if (kind == 1) throw new MissingCatchException();
            if (kind == 2) throw new IllegalStateException();
            return "ok";
        } catch (MissingCatchException expected) {
            return "optional";
        } catch (IllegalStateException expected) {
            return "ordinary";
        }
    }
}
class MissingCatchBase extends RuntimeException {}
class MissingCatchException extends MissingCatchBase {}

class CatchChild extends Catcher {
    static String own() { return "child"; }
}
