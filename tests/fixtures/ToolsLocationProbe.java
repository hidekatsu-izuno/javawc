import java.nio.file.Path;
import java.util.List;
import javax.tools.*;

public class ToolsLocationProbe {
    static int count;
    static void checkPath(Path actual, String expected) {
        // The guest and the reference VM have different working directories.
        Path cwd = Path.of("").toAbsolutePath();
        if (!actual.isAbsolute() || !actual.equals(cwd.resolve(expected).normalize()))
            throw new AssertionError(actual);
        System.out.println(cwd.relativize(actual));
    }
    public static void main(String[] args) throws Exception {
        for (StandardLocation s : StandardLocation.values()) {
            if (StandardLocation.locationFor(s.getName()) != s) throw new AssertionError(s);
        }
        for (String name : List.of("MODULE", "OTHER_MODULE", "MY_OUTPUT", "A MODULE B", "OUTPUT", "")) {
            var loc = StandardLocation.locationFor(name);
            if (loc != StandardLocation.locationFor(new String(name))) throw new AssertionError(name);
            System.out.println(loc.getName() + ":" + loc.isOutputLocation() + ":" + loc.isModuleOrientedLocation());
        }
        try {
            StandardLocation.locationFor(null);
            throw new AssertionError();
        } catch (NullPointerException expected) {}
        var compiler = ToolProvider.getSystemJavaCompiler();
        try (var fm = compiler.getStandardFileManager(null, null, null)) {
            try {
                fm.setPathFactory(null);
                throw new AssertionError();
            } catch (NullPointerException expected) {}
            fm.setPathFactory((first, more) -> {
                count++;
                if (more.length != 0) throw new AssertionError();
                return Path.of("redirect", first);
            });
            var sources = fm.getJavaFileObjectsFromStrings(List.of("A.java", "B.java"));
            int index = 0;
            for (var file : sources) checkPath(fm.asPath(file), index++ == 0 ? "redirect/A.java" : "redirect/B.java");
            if (index != 2) throw new AssertionError();
            checkPath(fm.asPath(fm.getJavaFileObjects("C.java").iterator().next()), "redirect/C.java");
            checkPath(fm.asPath(fm.getJavaFileObjects(Path.of("sub", "..", "D.java")).iterator().next()), "D.java");
            System.out.println(count);
        }
    }
}
