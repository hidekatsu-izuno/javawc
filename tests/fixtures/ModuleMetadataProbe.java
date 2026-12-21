import java.lang.classfile.Attributes;
import java.lang.classfile.ClassFile;
import java.lang.classfile.attribute.*;
import java.lang.constant.ModuleDesc;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

public class ModuleMetadataProbe {
    static void show(ModuleHashesAttribute hashes) {
        System.out.println(hashes.attributeName().stringValue() + " " + hashes.algorithm().stringValue()
                + " " + hashes.hashes().size());
        for (var entry : hashes.hashes()) {
            System.out.println(entry.moduleName().name().stringValue() + " " + Arrays.toString(entry.hash()));
        }
    }

    static void read(String file) throws Exception {
        byte[] bytes = ModuleMetadataProbe.class.getResourceAsStream(file).readAllBytes();
        var model = ClassFile.of().parse(bytes);
        var target = model.findAttribute(Attributes.moduleTarget());
        if (target.isPresent()) {
            var platform = target.get().targetPlatform();
            System.out.println(ModuleTargetAttribute.of(platform).targetPlatform().stringValue());
        }
        var flags = model.findAttribute(Attributes.moduleResolution());
        if (flags.isPresent()) System.out.println(flags.get().resolutionFlags());
        var attribute = model.findAttribute(Attributes.moduleHashes());
        if (attribute.isPresent()) {
            var hashes = attribute.get();
            show(hashes);
            for (var entry : hashes.hashes()) {
                var module = entry.moduleName();
                System.out.println(module.index());
                if (module.constantPool() != model.constantPool()
                        || model.constantPool().entryByIndex(module.index()) != module
                        || model.constantPool().entryByIndex(module.name().index()) != module.name())
                    throw new AssertionError();
            }
            System.out.println(hashes.hashes() == hashes.hashes());
        }
        if (file.equals("metadata.bin") && (attribute.isEmpty() || flags.isEmpty() || target.isEmpty()))
            throw new AssertionError();
    }

    public static void main(String[] args) throws Exception {
        read("base.bin");
        read("metadata.bin");
        System.out.println(ModuleResolutionAttribute.of(-1).resolutionFlags());
        System.out.println(ModuleTargetAttribute.of("other").targetPlatform().stringValue());
        byte[] bytes = {10, 20, -1};
        var first = ModuleHashInfo.of(ModuleDesc.of("sample.name"), bytes);
        var second = ModuleHashInfo.of(first.moduleName(), new byte[0]);
        System.out.println(first.hash() == bytes);
        var rows = new ModuleHashInfo[]{first, second};
        var a = ModuleHashesAttribute.of("sample", rows);
        rows[0] = null;
        bytes[1] = 42;
        show(a);
        var copy = new ArrayList<>(a.hashes());
        var b = ModuleHashesAttribute.of(a.algorithm(), copy);
        copy.clear();
        show(b);
        show(ModuleHashesAttribute.of("empty", List.of()));
        show(ModuleHashesAttribute.of(a.algorithm(), first));
        try {
            b.hashes().clear();
            throw new AssertionError();
        } catch (UnsupportedOperationException expected) { System.out.println("immutable"); }
        try {
            ModuleHashInfo.of(first.moduleName(), null);
            throw new AssertionError();
        } catch (NullPointerException expected) { System.out.println("null bytes"); }
    }
}
