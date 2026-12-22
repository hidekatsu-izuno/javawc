import java.nio.file.Path;
import javax.tools.*;

public class ToolsPathIdentityProbe {
    public static void main(String[] args) throws Exception {
        var compiler = ToolProvider.getSystemJavaCompiler();
        try (var fm = compiler.getStandardFileManager(null, null, null)) {
            Path root = Path.of(args[0]);
            var source = fm.getJavaFileObjects(root.resolve("A.java")).iterator().next();
            for (String name : new String[]{"A.java", "sub/../A.java", "Alias.java", "B.java"}) {
                var item = fm.getJavaFileObjects(root.resolve(name)).iterator().next();
                System.out.println(name);
                System.out.println(item.getName().equals(root.resolve(name).toString()));
                System.out.println(fm.isSameFile(source, item));
                System.out.println(item.equals(source));
                System.out.println(source.equals(item));
                System.out.println(item.hashCode() == fm.asPath(item).hashCode());
                System.out.println(fm.asPath(item).equals(fm.asPath(source)));
            }
            var missing = fm.getJavaFileObjects(root.resolve("none/../B.java")).iterator().next();
            var plain = fm.getJavaFileObjects(root.resolve("B.java")).iterator().next();
            System.out.println(missing.equals(plain));
            System.out.println(missing.hashCode() == plain.hashCode());
            System.out.println(source.equals(null));
            System.out.println(source.equals(fm.asPath(source)));
        }
    }
}
