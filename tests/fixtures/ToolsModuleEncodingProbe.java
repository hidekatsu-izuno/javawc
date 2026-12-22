import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.util.List;
import javax.tools.*;

public class ToolsModuleEncodingProbe {
    public static void main(String[] args) throws Exception {
        JavaCompiler compiler = ToolProvider.getSystemJavaCompiler();
        Path root = Path.of(args[0]);
        for (String mode : List.of("manager", "option", "command")) {
            String encoding = mode.equals("manager") ? "ISO-8859-1" : "UTF-16LE";
            String src = root.resolve(encoding).toString();
            String out = root.resolve(mode).toString();
            boolean ok;
            if (mode.equals("command")) {
                ok = compiler.run(null, null, null, "-proc:none", "-encoding", encoding,
                        "--module-source-path", src, "-m", "example.app", "-d", out) == 0;
            } else {
                var charset = mode.equals("manager") ? StandardCharsets.ISO_8859_1 : null;
                try (var manager = compiler.getStandardFileManager(null, null, charset)) {
                    JavaFileManager files = new ForwardingJavaFileManager<>(manager) {
                        @Override public JavaFileObject getJavaFileForOutput(Location location, String name,
                                JavaFileObject.Kind kind, FileObject sibling) throws java.io.IOException {
                            if (name.equals("api.Value")) {
                                if (sibling == null || !sibling.getName().endsWith("/api/Value.java"))
                                    throw new AssertionError("missing implicit source");
                                System.out.println("sibling=" + sibling.getCharContent(false).toString().contains("'é'"));
                            }
                            return super.getJavaFileForOutput(location, name, kind, sibling);
                        }
                    };
                    var options = new java.util.ArrayList<>(List.of("-proc:none", "-d", out,
                            "--module-source-path", src, "--module", "example.app"));
                    if (charset == null) options.addAll(List.of("-encoding", encoding));
                    ok = compiler.getTask(null, files, null, options, null, null).call();
                }
            }
            if (!ok) throw new AssertionError(mode);
            System.out.println(mode + "=" + ok);
        }
        try (var manager = compiler.getStandardFileManager(null, null, StandardCharsets.ISO_8859_1)) {
            var diagnostics = new DiagnosticCollector<JavaFileObject>();
            var options = List.of("-proc:none", "-d", root.resolve("invalid").toString(),
                    "--module-source-path", root.resolve("broken").toString(), "--module", "example.app");
            if (compiler.getTask(null, manager, diagnostics, options, null, null).call())
                throw new AssertionError("accepted unresolved name");
            var d = diagnostics.getDiagnostics().get(0);
            var file = d.getSource();
            if (file == null || !file.getName().endsWith("/api/Value.java")
                    || !file.getCharContent(false).toString().contains("café"))
                throw new AssertionError("incorrect diagnostic source");
            System.out.println(file.getKind() + ":" + d.getKind() + ":" + d.getLineNumber() + ":"
                    + d.getColumnNumber() + ":" + d.getStartPosition() + ":" + d.getEndPosition());
        }
    }
}
