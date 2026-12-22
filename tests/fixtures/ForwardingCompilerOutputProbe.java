import javax.tools.*;

public class ForwardingCompilerOutputProbe {
    public static void main(String[] args) throws Exception {
        var output = new JavaCompilerFileManagerProbe.Output();
        var compiler = ToolProvider.getSystemJavaCompiler();
        try (var manager = new ForwardingJavaFileManager<StandardJavaFileManager>(
                compiler.getStandardFileManager(null, null, null)) {
            @Override public JavaFileObject getJavaFileForOutput(Location location, String name,
                    JavaFileObject.Kind kind, FileObject sibling) {
                return output.file(location, name, kind, sibling);
            }
        }) {
            JavaCompilerFileManagerProbe.verify(manager, output);
        }
    }
}
