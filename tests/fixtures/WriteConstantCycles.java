import java.lang.classfile.ClassFile;
import java.lang.classfile.constantpool.ConstantDynamicEntry;
import java.lang.constant.*;
import java.nio.ByteBuffer;
import java.nio.file.*;
import java.util.*;
import static java.lang.constant.ConstantDescs.*;

public class WriteConstantCycles {
    public static void main(String[] args) throws Exception {
        var resolver = MethodHandleDesc.ofMethod(DirectMethodHandleDesc.Kind.STATIC,
                ClassDesc.of("ConstantCycleProbe"), "resolve",
                MethodTypeDesc.of(CD_Object, CD_MethodHandles_Lookup, CD_String, CD_Class, CD_Object.arrayType()));
        var ok = DynamicConstantDesc.ofNamed(resolver, "ok", CD_Object);
        var broken = DynamicConstantDesc.ofNamed(resolver, "broken", CD_Object);
        var shared = DynamicConstantDesc.ofNamed(resolver, "shared", CD_Object, ok);
        var sites = new DynamicConstantDesc<?>[]{
            DynamicConstantDesc.ofNamed(resolver, "self", CD_Object, ok, "self"),
            DynamicConstantDesc.ofNamed(resolver, "left", CD_Object, "right"),
            DynamicConstantDesc.ofNamed(resolver, "right", CD_Object, "left"),
            DynamicConstantDesc.ofNamed(resolver, "failure", CD_Object, broken, "failure"),
            DynamicConstantDesc.ofNamed(resolver, "diamond", CD_Object, shared, shared, ok),
            ok
        };
        var cf = ClassFile.of();
        byte[] bytes = cf.build(ClassDesc.of("Cycles"), builder -> {
            builder.withVersion(55, 0);
            for (var site : sites) {
                builder.withMethodBody(site.constantName(), MethodTypeDesc.of(CD_Object), ClassFile.ACC_STATIC,
                        code -> code.ldc(site).areturn());
            }
        });
        // DynamicConstantDesc is immutable. Replace the last argument of
        // each bootstrap with a reference to the named constant pool entry.
        var pool = cf.parse(bytes).constantPool();
        var entries = new HashMap<String, ConstantDynamicEntry>();
        for (var entry : pool) {
            if (entry instanceof ConstantDynamicEntry dynamic) entries.put(dynamic.name().stringValue(), dynamic);
        }
        var buffer = ByteBuffer.wrap(bytes);
        for (var edge : Map.of("self", "self", "left", "right", "right", "left", "failure", "failure").entrySet()) {
            var bsm = entries.get(edge.getKey()).bootstrap();
            var arguments = bsm.arguments();
            var record = ByteBuffer.allocate(4 + 2 * arguments.size());
            record.putShort((short)bsm.bootstrapMethod().index()).putShort((short)arguments.size());
            for (var arg : arguments) record.putShort((short)arg.index());
            int position = -1;
            for (int i = 0; i <= bytes.length - record.capacity(); i++) {
                if (Arrays.equals(bytes, i, i + record.capacity(), record.array(), 0, record.capacity())) {
                    if (position >= 0) throw new AssertionError("ambiguous bootstrap record");
                    position = i + record.capacity() - 2;
                }
            }
            if (position < 0) throw new AssertionError("missing bootstrap record");
            buffer.putShort(position, (short)entries.get(edge.getValue()).index());
        }
        Files.write(Path.of(args[0], "Cycles.class"), bytes);
    }
}
