import java.io.File;
import java.io.IOException;
import java.nio.file.LinkOption;
import java.util.Arrays;

public final class FileCanonicalProbe {
    private static void show(String label, String name) {
        try {
            File file = new File(name);
            System.out.println(label + "=" + file.getCanonicalPath()
                    + "|" + file.getCanonicalFile().getPath());
        } catch (IOException failure) {
            System.out.println(label + "=" + failure.getClass().getSimpleName()
                    + "|" + failure.getMessage());
        }
    }

    private static String repeated(int length) {
        char[] value = new char[length];
        Arrays.fill(value, 'a');
        return new String(value);
    }

    public static void main(String[] args) throws Exception {
        if (args.length != 0) {
            show("escape", "escape/outside");
            return;
        }
        show("cwd", "");
        show("dot", ".");
        show("parent", "..");
        show("root", "/");
        show("regular", "actual/item");
        show("symlink-directory", "link");
        show("symlink-file", "item-link");
        show("symlink-parent", "deep/..");
        show("relative-target", "actual/up/item");
        show("existing-prefix", "link/missing/../item");
        show("missing-prefix", "missing/../link/item");
        show("regular-parent", "actual/item/../inside");
        show("non-directory-prefix", "actual/item/child");
        show("dangling", "dangling");
        show("dangling-parent", "dangling/item");
        show("loop", "loop1");
        show("loop-parent", "loop1/missing");
        show("long-leaf", repeated(256));
        show("long-parent", repeated(256) + "/suffix");
        show("long-path", repeated(4100));
        show("invalid", "path" + (char) 0 + "name");
        File overridden = new File("unused") {
            @Override
            public String getCanonicalPath() {
                return "/override/./example";
            }
        };
        System.out.println("callback=" + overridden.getCanonicalFile().getPath());
        System.out.println("checked=" + File.class.getMethod("getCanonicalPath")
                .getExceptionTypes()[0].getName() + "|" + File.class.getMethod("getCanonicalFile")
                .getExceptionTypes()[0].getName());
        System.out.println("real-path=" + new File("link").toPath().toRealPath() + "|"
                + new File("link").toPath().toRealPath(LinkOption.NOFOLLOW_LINKS));
        try {
            new File("missing").toPath().toRealPath();
            System.out.println("real-missing=unexpected");
        } catch (IOException failure) {
            System.out.println("real-missing=" + failure.getClass().getSimpleName());
        }
    }
}
