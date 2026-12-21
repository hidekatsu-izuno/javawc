import java.lang.classfile.*;
import java.lang.classfile.attribute.*;
import java.lang.classfile.constantpool.ConstantPoolBuilder;
import java.lang.constant.*;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import static java.lang.classfile.ClassFile.*;
import static java.lang.constant.ConstantDescs.*;

public class ModuleBuildProbe {
    static void extras(ClassBuilder b) {
        b.with(ModulePackagesAttribute.ofNames(PackageDesc.of("demo.api"), PackageDesc.of("demo.impl")));
        b.with(ModuleMainClassAttribute.of(ClassDesc.of("demo.api.Main")));
    }

    public static void main(String[] args) throws Exception {
        var cf = ClassFile.of();
        var root = Path.of(args[0]);
        var base = ModuleDesc.of("java.base");
        var logging = ModuleDesc.of("java.logging");
        var service = ClassDesc.of("java.lang.Runnable");
        var attr = ModuleAttribute.of(ModuleDesc.of("demo.app"), b -> b.moduleVersion("1.2")
            .requires(base, ACC_MANDATED, null)
            .requires(logging, ACC_TRANSITIVE, "25")
            .exports(PackageDesc.of("demo.api"), 0)
            .opens(PackageDesc.of("demo.impl"), 0, base, logging)
            .uses(service)
            .provides(service, ClassDesc.of("demo.impl.First"), ClassDesc.of("demo.impl.Second")));
        if (args.length > 1) {
            try {
                cf.buildModuleTo(root.resolve("denied.class"), attr);
                throw new AssertionError("write outside the allowed directories");
            } catch (java.io.IOException denied) {
                System.out.println("denied");
            }
            return;
        }
        var plain = root.resolve("plain.bin");
        var module = root.resolve("module-info.class");
        cf.buildModuleTo(plain, attr);
        cf.buildModuleTo(module, attr, ModuleBuildProbe::extras);
        try {
            cf.buildModuleTo(module, attr, b -> { throw new IllegalArgumentException(); });
            throw new AssertionError("missing callback failure");
        } catch (IllegalArgumentException expected) {
            // A failed callback must not truncate the previous descriptor.
        }
        System.out.println(Arrays.equals(cf.buildModule(attr), Files.readAllBytes(plain)));
        System.out.println(Arrays.equals(cf.buildModule(attr, ModuleBuildProbe::extras), Files.readAllBytes(module)));
        System.out.println(cf.parse(module).flags().flagsMask());
        Files.write(root.resolve("extra.bin"), cf.buildModule(attr, b -> {
            b.with(ModuleTargetAttribute.of("custom-架構"));
            b.with(ModuleResolutionAttribute.of(0x8001));
            b.with(ModuleHashesAttribute.of("sample",
                ModuleHashInfo.of(base, new byte[]{0, 127, -128, -1}),
                ModuleHashInfo.of(logging, new byte[0])));
        }));

        cf.buildTo(root.resolve("demo/api/Main.class"), ClassDesc.of("demo.api.Main"), b ->
            b.withMethodBody("main", MethodTypeDesc.of(CD_void, CD_String.arrayType()),
                ACC_PUBLIC | ACC_STATIC, c -> c.return_()));
        var pool = ConstantPoolBuilder.of();
        var entry = pool.classEntry(ClassDesc.of("demo.impl.Helper"));
        cf.buildTo(root.resolve("demo/impl/Helper.class"), entry, pool, b ->
            b.withMethodBody("value", MethodTypeDesc.of(CD_int), ACC_PUBLIC | ACC_STATIC,
                c -> c.iconst_3().ireturn()));
    }
}
