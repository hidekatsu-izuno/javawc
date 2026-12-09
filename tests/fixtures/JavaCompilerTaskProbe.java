import java.io.StringWriter;
import java.net.URI;
import java.util.Arrays;
import java.util.Collections;
import java.util.Locale;
import java.util.concurrent.Callable;
import javax.tools.Diagnostic;
import javax.tools.DiagnosticCollector;
import javax.tools.JavaCompiler;
import javax.tools.JavaFileObject;
import javax.tools.SimpleJavaFileObject;
import javax.tools.ToolProvider;

public class JavaCompilerTaskProbe {
    public static void main(String[] args) throws Exception {
        JavaCompiler compiler = ToolProvider.getSystemJavaCompiler();
        Source first = new Source("Twice", "package generated; public class Twice {"
                + "public static int of(int input) { return input * 2; }}");
        Source second = new Source("Answer", "package generated; public class Answer {"
                + "public static int value() { return Twice.of(21); }}");
        JavaCompiler.CompilationTask task = compiler.getTask(null, null, null,
                Arrays.asList("-proc:none", "-d", "classes"), null, Arrays.asList(first, second));
        task.setLocale(Locale.ROOT);
        task.setProcessors(Collections.emptyList());
        System.out.println(first.reads + second.reads == 0);
        Callable<Boolean> callable = task;
        System.out.println(callable.call());
        System.out.println(first.reads > 0 && second.reads > 0);
        try {
            task.call();
            System.out.println(false);
        } catch (IllegalStateException expected) {
            System.out.println(true);
        }

        Source broken = new Source("Broken", "public class Broken {\r\n"
                + "\tpublic static int value() { return 40 + ; }\r\n}");
        DiagnosticCollector<JavaFileObject> collector = new DiagnosticCollector<>();
        JavaCompiler.CompilationTask bad = compiler.getTask(null, null, collector, null, null,
                Collections.singletonList(broken));
        System.out.println(bad.call());
        Diagnostic<? extends JavaFileObject> diagnostic = collector.getDiagnostics().get(0);
        System.out.println(diagnostic.getKind() == Diagnostic.Kind.ERROR);
        System.out.println(diagnostic.getSource() == broken);
        System.out.println(diagnostic.getLineNumber());
        System.out.println(diagnostic.getColumnNumber() > 1);
        System.out.println(diagnostic.getMessage(Locale.ROOT).length() > 0);

        StringWriter messages = new StringWriter();
        System.out.println(compiler.getTask(messages, null, null, null, null,
                Collections.singletonList(broken)).call());
        System.out.println(messages.toString().length() > 0);
        try {
            compiler.getTask(null, null, null, Collections.singletonList("--bad-option"), null,
                    Collections.singletonList(first));
            System.out.println(false);
        } catch (IllegalArgumentException expected) {
            System.out.println(true);
        }

        final RuntimeException original = new IllegalStateException("source callback failed");
        JavaFileObject inaccessible = new SimpleJavaFileObject(
                URI.create("string:///Inaccessible.java"), JavaFileObject.Kind.SOURCE) {
            @Override
            public CharSequence getCharContent(boolean ignoreEncodingErrors) {
                throw original;
            }
        };
        try {
            compiler.getTask(null, null, null, null, null,
                    Collections.singletonList(inaccessible)).call();
            System.out.println(false);
        } catch (RuntimeException expected) {
            System.out.println(expected.getCause() == original);
        }

        final RuntimeException listenerError = new IllegalStateException("listener failed");
        try {
            compiler.getTask(null, null, diagnosticValue -> { throw listenerError; }, null, null,
                    Collections.singletonList(broken)).call();
            System.out.println(false);
        } catch (RuntimeException expected) {
            System.out.println(expected.getCause() == listenerError);
        }
    }

    static final class Source extends SimpleJavaFileObject {
        final String content;
        int reads;

        Source(String name, String content) {
            super(URI.create("string:///" + name + ".java"), Kind.SOURCE);
            this.content = content;
        }

        @Override
        public CharSequence getCharContent(boolean ignoreEncodingErrors) {
            reads++;
            return content;
        }
    }
}
