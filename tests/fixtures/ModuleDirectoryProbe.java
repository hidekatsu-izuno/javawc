package test;

import api.Access;
import java.lang.module.ModuleReader;
import java.net.URL;
import java.util.Set;
import java.util.stream.Collectors;

public class ModuleDirectoryProbe {
    private static void check(ModuleReader reader, Set<String> names, String name) throws Exception {
        ClassLoader loader = Access.class.getClassLoader();
        URL url = loader.getResource(name);
        String location = reader.find(name).map(Object::toString).orElse("");
        System.out.println(name + " " + Access.own(name)
                + " " + Access.read(Access.class.getModule().getResourceAsStream(name))
                + " " + Access.read(Access.class.getResourceAsStream("/" + name))
                + " " + Access.read(loader.getResourceAsStream(name))
                + " " + (url != null && url.toString().endsWith("/"))
                + " " + loader.getResources(name).hasMoreElements()
                + " " + names.contains(name)
                + " " + location.endsWith("/")
                + " " + Access.read(reader.open(name).orElse(null))
                + " " + location.substring(location.lastIndexOf('!') + 1));
    }

    public static void main(String[] args) throws Exception {
        var lib = ModuleLayer.boot().configuration().findModule("lib").get();
        try (ModuleReader reader = lib.reference().open()) {
            Set<String> names = reader.list().collect(Collectors.toSet());
            for (int version : new int[]{11, 17, 21, 25, 26}) {
                check(reader, names, "META-INF/versions/" + version + "/opened/data.txt");
            }
            for (String pkg : new String[]{"secret", "api", "shared", "opened"}) {
                for (String suffix : new String[]{"", "/", "/data.txt", "/Marker.class",
                        "/sub", "/sub/", "/sub/more.txt"}) {
                    check(reader, names, pkg + suffix);
                }
            }
            for (String name : new String[]{"collision", "collision/", "implicit", "implicit/",
                    "only.txt", "dir", "dir/", "META-INF/test",
                    "META-INF/versions/11/secret/data.txt",
                    "META-INF/versions/11/only.txt", "META-INF/versions/11/dir/",
                    "META-INF/versions/11/opened/Marker.class"}) {
                check(reader, names, name);
            }
        }
    }
}
