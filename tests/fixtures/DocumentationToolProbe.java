import java.io.*;
import java.net.URI;
import java.util.*;
import javax.tools.*;

@SuppressWarnings("removal")
public class DocumentationToolProbe {
    static class Input extends SimpleJavaFileObject {
        Input() {
            super(URI.create("string:///demo/Widget.java"), JavaFileObject.Kind.SOURCE);
        }
        public CharSequence getCharContent(boolean ignored) {
            return "package demo; /** Widget overview. */ public class Widget {}";
        }
    }
    public static void main(String[] args) throws Exception {
        DocumentationTool docs = ToolProvider.getSystemDocumentationTool();
        System.out.println(docs.name());
        System.out.println(ToolProvider.getSystemToolClassLoader() == null);
        System.out.println(docs.isSupportedOption("-quiet"));
        System.out.println(docs.isSupportedOption("--release"));
        System.out.println(docs.isSupportedOption("-invalid"));
        for (DocumentationTool.Location location : DocumentationTool.Location.values()) {
            System.out.println(location.getName() + ":" + location.isOutputLocation());
            if (DocumentationTool.Location.valueOf(location.name()) != location) throw new AssertionError();
        }
        try (var fm = docs.getStandardFileManager(null, null, null)) {
            var task = docs.getTask(new StringWriter(), fm, null, null,
                    List.of("-quiet", "-d", args[0] + "/task"), List.of(new Input()));
            task.setLocale(Locale.ROOT);
            System.out.println(task.call());
            try {
                task.call();
                throw new AssertionError();
            } catch (IllegalStateException expected) {
                System.out.println("one-shot");
            }
        }
        System.out.println(docs.run(null, null, null, "-quiet", "-d", args[0] + "/run", args[0] + "/Example.java"));
    }
}
