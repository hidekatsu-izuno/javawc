import javax.tools.JavaFileObject;
import javax.tools.JavaFileObject.Kind;
import javax.tools.StandardJavaFileManager;
import javax.tools.ToolProvider;

public class ToolsFileIdentityProbe {
    static JavaFileObject file(StandardJavaFileManager manager, String path) {
        return manager.getJavaFileObjects(path).iterator().next();
    }

    public static void main(String[] args) throws Exception {
        try (StandardJavaFileManager manager = ToolProvider.getSystemJavaCompiler()
                .getStandardFileManager(null, null, null)) {
            JavaFileObject a = file(manager, args[0] + "/src/Demo.java");
            JavaFileObject b = file(manager, args[0] + "/src/./Demo.java");
            JavaFileObject c = file(manager, args[0] + "/out/Demo.java");
            System.out.println(a.equals(b));
            System.out.println(a.hashCode() == b.hashCode());
            System.out.println(manager.isSameFile(a, b));
            System.out.println(a.equals(c));
            System.out.println(a.equals(null));
            System.out.println(a.equals(a.toUri()));
            System.out.println(a.isNameCompatible("Demo", Kind.SOURCE));
            System.out.println(a.isNameCompatible("src/Demo", Kind.SOURCE));
            System.out.println(a.isNameCompatible("Demo.java", Kind.OTHER));
            try {
                System.out.println(a.isNameCompatible(null, Kind.SOURCE));
            } catch (NullPointerException expected) {
                System.out.println("null name");
            }
        }
    }
}
