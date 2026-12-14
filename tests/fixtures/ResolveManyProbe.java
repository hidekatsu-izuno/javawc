import java.nio.file.*;

public class ResolveManyProbe {
    public static void main(String[] args) {
        Path item = Paths.get("base");
        System.out.println(item.resolve("a", "b", "", "../c"));
        System.out.println(item.resolve("a", "/root", "c"));
        System.out.println(item.resolve(Paths.get("a"), Paths.get("/b"), Paths.get("c")));
        System.out.println(item.resolve("first", new String[0]));
        Path wrapped = new PathDefaultsProbe.Item("wrapped", new PathDefaultsProbe.Storage());
        System.out.println(wrapped.resolve("one", "two", "three"));
        System.out.println(wrapped.resolve(Paths.get("a"), Paths.get("b")));
        try {
            wrapped.resolve("ok", (String[]) null);
            throw new AssertionError();
        } catch (NullPointerException expected) {
            System.out.println("null options");
        }
        try {
            item.resolve("ok", "first", null);
            throw new AssertionError();
        } catch (NullPointerException expected) {
            System.out.println("null element");
        }
    }
}
