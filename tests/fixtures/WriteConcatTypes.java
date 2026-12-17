import java.lang.classfile.ClassFile;
import java.lang.constant.*;
import java.nio.file.*;
import java.util.Arrays;

import static java.lang.constant.ConstantDescs.*;
import static java.lang.constant.DirectMethodHandleDesc.Kind.STATIC;

public class WriteConcatTypes {
    public static void main(String[] args) throws Exception {
        var factory = ClassDesc.of("java.lang.invoke.StringConcatFactory");
        var plain = MethodHandleDesc.ofMethod(STATIC, factory, "makeConcat",
                MethodTypeDesc.of(CD_CallSite, CD_MethodHandles_Lookup, CD_String, CD_MethodType));
        var recipe = MethodHandleDesc.ofMethod(STATIC, factory, "makeConcatWithConstants",
                MethodTypeDesc.of(CD_CallSite, CD_MethodHandles_Lookup, CD_String, CD_MethodType,
                        CD_String, CD_Object.arrayType()));
        var resolve = MethodHandleDesc.ofMethod(STATIC, ClassDesc.of("ConcatTypeProbe"), "resolve",
                MethodTypeDesc.of(CD_Object, CD_MethodHandles_Lookup, CD_String, CD_Class));
        var token = DynamicConstantDesc.ofNamed(resolve, "token", CD_Object);
        var wrapper = MethodTypeDesc.of(CD_void);
        var bytes = ClassFile.of().build(ClassDesc.of("ConcatTypes"), builder -> {
            builder.withVersion(55, 0);
            var types = new ClassDesc[]{CD_int, CD_void, CD_Integer, ClassDesc.of("java.util.List"),
                    CD_int.arrayType(), CD_Object, ClassDesc.of("java.lang.CharSequence")};
            for (int i = 0; i < types.length; i++) {
                var result = types[i];
                var site = DynamicCallSiteDesc.of(plain, "makeConcat", MethodTypeDesc.of(result, CD_int));
                builder.withMethodBody("result" + i, wrapper, ClassFile.ACC_STATIC, code -> {
                    code.iconst_1().invokedynamic(site);
                    if (!result.equals(CD_void)) code.pop();
                    code.return_();
                });
            }
            for (int slots : new int[]{200, 201, 202}) {
                var params = new ClassDesc[(slots + 1) / 2];
                Arrays.fill(params, CD_long);
                if (slots % 2 != 0) params[params.length - 1] = CD_int;
                var site = DynamicCallSiteDesc.of(plain, "makeConcat", MethodTypeDesc.of(CD_String, params));
                builder.withMethodBody("slots" + slots, wrapper, ClassFile.ACC_STATIC, code -> {
                    for (var p : params) {
                        if (p.equals(CD_long)) code.lconst_1();
                        else code.iconst_1();
                    }
                    code.invokedynamic(site).pop().return_();
                });
            }
            var invalid = DynamicCallSiteDesc.of(recipe, "makeConcatWithConstants",
                    MethodTypeDesc.of(CD_int), "\2", token);
            var throwing = DynamicCallSiteDesc.of(recipe, "makeConcatWithConstants",
                    MethodTypeDesc.of(CD_int), "\2", DynamicConstantDesc.ofNamed(resolve, "broken", CD_Object));
            var missing = DynamicCallSiteDesc.of(recipe, "makeConcatWithConstants", MethodTypeDesc.of(CD_String));
            var extra = DynamicCallSiteDesc.of(plain, "makeConcat", MethodTypeDesc.of(CD_String), "x");
            builder.withMethodBody("invalid", wrapper, ClassFile.ACC_STATIC,
                    code -> code.invokedynamic(invalid).pop().return_());
            builder.withMethodBody("throwing", wrapper, ClassFile.ACC_STATIC,
                    code -> code.invokedynamic(throwing).pop().return_());
            builder.withMethodBody("missing", wrapper, ClassFile.ACC_STATIC,
                    code -> code.invokedynamic(missing).pop().return_());
            builder.withMethodBody("extra", wrapper, ClassFile.ACC_STATIC,
                    code -> code.invokedynamic(extra).pop().return_());
        });
        Files.write(Path.of(args[0], "ConcatTypes.class"), bytes);
    }
}
