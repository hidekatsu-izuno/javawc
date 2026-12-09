import java.util.Set;
import javax.tools.JavaFileManager.Location;
import javax.tools.JavaFileObject;
import javax.tools.StandardLocation;
import javax.tools.ToolProvider;

public class JavaCompilerSystemModulesProbe {
    public static void main(String[] args) throws Exception {
        try (var fm = ToolProvider.getSystemJavaCompiler().getStandardFileManager(null, null, null)) {
            var loc = StandardLocation.SYSTEM_MODULES;
            System.out.println(fm.hasLocation(loc));
            Location base = fm.getLocationForModule(loc, "java.base");
            System.out.println(base.getName());
            System.out.println(fm.hasLocation(base));
            System.out.println(fm.inferModuleName(base));
            System.out.println(fm.getLocationForModule(loc, "missing.module") == null);
            boolean found = false;
            for (Set<Location> group : fm.listLocationsForModules(loc)) {
                found |= group.contains(base);
            }
            System.out.println(found);
            var file = fm.getJavaFileForInput(base, "java.lang.String", JavaFileObject.Kind.CLASS);
            System.out.println(file.getName());
            System.out.println(file.toUri());
            System.out.println(fm.inferBinaryName(base, file));
            System.out.println(fm.getLocationForModule(loc, file) == base);
            var descriptor = fm.getJavaFileForInput(base, "module-info", JavaFileObject.Kind.CLASS);
            System.out.println(descriptor.toUri());
            try (var input = file.openInputStream()) {
                byte[] header = input.readNBytes(4);
                System.out.println(header.length == 4
                        && header[0] == (byte) 0xca && header[1] == (byte) 0xfe
                        && header[2] == (byte) 0xba && header[3] == (byte) 0xbe);
            }
            System.out.println(fm.getJavaFileForInput(base, "java.lang.String", JavaFileObject.Kind.SOURCE) == null);
            System.out.println(fm.getJavaFileForInput(base, "java.net.http.HttpClient", JavaFileObject.Kind.CLASS) == null);
            boolean foundClass = false;
            for (var entry : fm.list(base, "java.lang", Set.of(JavaFileObject.Kind.CLASS), false)) {
                foundClass |= fm.isSameFile(file, entry);
            }
            System.out.println(foundClass);
        }
    }
}
