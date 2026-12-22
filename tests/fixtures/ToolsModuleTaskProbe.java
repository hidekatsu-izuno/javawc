import java.nio.file.Path;
import java.util.List;
import javax.tools.*;

public class ToolsModuleTaskProbe {
    public static void main(String[] args) throws Exception {
        JavaCompiler compiler = ToolProvider.getSystemJavaCompiler();
        Path root = Path.of(args[0]);
        Path src = root.resolve("src");
        if (args.length > 1) {
            compileSelected(compiler, root, src);
            return;
        }
        compileImplicit(compiler, root);
        Path api = src.resolve("example.api");
        Path app = src.resolve("example.app");
        List<Path> sources = List.of(app.resolve("module-info.java"), app.resolve("app/Answer.java"),
                api.resolve("module-info.java"), api.resolve("api/Value.java"));
        for (String mode : List.of("task", "forward", "command")) {
            String destination = root.resolve(mode).toString();
            boolean success;
            if (mode.equals("command")) {
                success = compiler.run(null, null, null, "-proc:none", "-d", destination,
                        "--module-source-path", src.toString(), sources.get(0).toString(),
                        sources.get(1).toString(), sources.get(2).toString(), sources.get(3).toString()) == 0;
            } else {
                try (var manager = compiler.getStandardFileManager(null, null, null)) {
                    JavaFileManager output = mode.equals("forward")
                            ? new ForwardingJavaFileManager<>(manager) {} : manager;
                    var units = manager.getJavaFileObjectsFromPaths(sources);
                    var options = List.of("-proc:none", "-d", destination, "--module-source-path", src.toString());
                    success = compiler.getTask(null, output, null, options, null, units).call();
                }
            }
            System.out.println(mode + "=" + success);
            if (!success) throw new AssertionError(mode);
        }
        System.out.println(compiler.isSupportedOption("--module"));
        System.out.println(compiler.isSupportedOption("-m"));
        compileSelected(compiler, root, src);
        try (var manager = compiler.getStandardFileManager(null, null, null)) {
            Path cycle = root.resolve("cycle");
            var files = manager.getJavaFileObjects(cycle.resolve("cycle.a/module-info.java"),
                    cycle.resolve("cycle.b/module-info.java"), cycle.resolve("cycle.c/module-info.java"));
            var diagnostics = new DiagnosticCollector<JavaFileObject>();
            var options = List.of("-proc:none", "-d", root.resolve("invalid").toString(),
                    "--module-source-path", cycle.toString());
            var task = compiler.getTask(null, manager, diagnostics, options, null, files);
            if (task.call() || diagnostics.getDiagnostics().isEmpty()) throw new AssertionError("cycle accepted");
            System.out.println("cycle rejected");
        }
    }

    static void compileImplicit(JavaCompiler compiler, Path root) throws Exception {
        String src = root.resolve("implicit").toString();
        for (String mode : List.of("implicitTask", "implicitForward", "implicitRun", "descriptorOnly")) {
            String out = root.resolve(mode).toString();
            String module = mode.equals("descriptorOnly") ? "example.unused" : "example.consumer";
            boolean ok;
            if (mode.equals("implicitRun")) {
                ok = compiler.run(null, null, null, "-proc:none", "-d", out,
                        "--module-source-path", src, "-m", module) == 0;
            } else {
                try (var manager = compiler.getStandardFileManager(null, null, null)) {
                    JavaFileManager output = mode.equals("implicitForward")
                            ? new ForwardingJavaFileManager<>(manager) {} : manager;
                    var opts = List.of("-proc:none", "-d", out, "--module-source-path", src, "--module", module);
                    ok = compiler.getTask(null, output, null, opts, null, null).call();
                }
            }
            System.out.println(mode + "=" + ok);
            if (!ok) throw new AssertionError(mode);
        }
    }

    static void compileSelected(JavaCompiler compiler, Path root, Path src) throws Exception {
        for (String mode : List.of("selected", "short", "inline")) {
            Path destination = root.resolve(mode);
            String names = "example.app,example.api";
            long first = 0;
            for (int i = 0; i < 2; i++) {
                boolean ok;
                if (mode.equals("short")) {
                    ok = compiler.run(null, null, null, "-proc:none", "-d", destination.toString(),
                            "--module-source-path", src.toString(), "-m", names) == 0;
                } else {
                    try (var manager = compiler.getStandardFileManager(null, null, null)) {
                        var opts = new java.util.ArrayList<>(List.of("-proc:none", "-d", destination.toString(),
                                "--module-source-path", src.toString()));
                        if (mode.equals("inline")) opts.add("--module=" + names);
                        else opts.addAll(List.of("--module", names));
                        ok = compiler.getTask(null, manager, null, opts, null, null).call();
                    }
                }
                if (!ok) throw new AssertionError(mode);
                long stamp = destination.resolve("example.app/app/Answer.class").toFile().lastModified();
                if (stamp == 0 || (i == 1 && stamp != first)) throw new AssertionError("stale " + mode);
                first = stamp;
            }
            System.out.println(mode + "=true");
        }
    }
}
