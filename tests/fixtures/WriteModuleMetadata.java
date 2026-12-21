import java.lang.classfile.ClassFile;
import java.lang.classfile.attribute.*;
import java.lang.constant.ModuleDesc;
import java.nio.file.Files;
import java.nio.file.Path;

// Runs on the reference JDK only. Both readers receive identical class bytes.
public class WriteModuleMetadata {
    public static void main(String[] args) throws Exception {
        var root = Path.of(args[0]);
        try (var in = Object.class.getModule().getResourceAsStream("module-info.class")) {
            Files.write(root.resolve("base.bin"), in.readAllBytes());
        }
        var module = ModuleAttribute.of(ModuleDesc.of("sample.metadata"), b -> {});
        byte[] bytes = ClassFile.of().buildModule(module, b -> {
            b.with(ModuleTargetAttribute.of("custom-架構"));
            b.with(ModuleResolutionAttribute.of(0x8001));
            b.with(ModuleHashesAttribute.of("sample",
                    ModuleHashInfo.of(ModuleDesc.of("first"), new byte[]{0, 127, -128, -1}),
                    ModuleHashInfo.of(ModuleDesc.of("second"), new byte[0])));
        });
        Files.write(root.resolve("metadata.bin"), bytes);
    }
}
