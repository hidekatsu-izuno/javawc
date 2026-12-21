import java.lang.classfile.ClassFile;

public class DebugStringProbe {
    public static void main(String[] args) throws Exception {
        var model = ClassFile.of().parse(DebugStringProbe.class.getResourceAsStream("/input.bin").readAllBytes());
        System.out.print(model.toDebugString());
        for (var f : model.fields()) System.out.print(f.toDebugString());
        for (var m : model.methods()) {
            System.out.print(m.toDebugString());
            if (m.code().isPresent()) System.out.print(m.code().get().toDebugString());
        }
    }
}
