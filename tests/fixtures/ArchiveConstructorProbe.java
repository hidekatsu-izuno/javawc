import java.util.ArrayList;
import java.util.List;

// Resolve a concrete class at run time in a plain executable JAR. The archive
// has no servlet deployment and needs no request or session to start.
@SuppressWarnings({"deprecation", "unchecked"})
public class ArchiveConstructorProbe {
    public static class Application extends ArrayList<String> {
        static int constructions;
        // Class.newInstance cannot select this overload.
        public Application(int unused) {
            throw new AssertionError("unreachable constructor");
        }
        public Application() {
            add("app-" + ++constructions);
        }
    }

    public static void main(String[] args) throws Exception {
        for (String name : new String[] {Application.class.getName(), "java.util.ArrayList",
                Application.class.getName()}) {
            List<String> list = (List<String>) Class.forName(name).newInstance();
            list.add("ok");
            System.out.println(list.getClass().getName() + " " + list);
        }
    }
}
