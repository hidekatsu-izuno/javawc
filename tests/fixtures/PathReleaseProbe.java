import java.nio.file.Path;
import java.nio.file.Paths;

public class PathReleaseProbe {
    public static void main(String[] args) throws Exception {
        Path base = Paths.get("x/y");
        System.out.println(base.resolve("z"));
        System.out.println(base.resolveSibling("z"));
        for (Path item : base) System.out.println(item);
        System.out.println(Path.class.getMethod("resolve", String.class).isDefault());
        try {
            System.out.println(Path.class.getMethod("resolve", String.class, String[].class).isVarArgs());
        } catch (NoSuchMethodException expected) {
            System.out.println("old");
        }
    }
}
