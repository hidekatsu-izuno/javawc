import java.lang.classfile.ClassFile;
import java.lang.constant.*;
import java.nio.file.*;

import static java.lang.constant.ConstantDescs.*;
import static java.lang.constant.DirectMethodHandleDesc.Kind.STATIC;

public class WriteConcatRecipes {
    public static void main(String[] args) throws Exception {
        var concat = MethodHandleDesc.ofMethod(STATIC, ClassDesc.of("java.lang.invoke.StringConcatFactory"),
                "makeConcatWithConstants", MethodTypeDesc.of(CD_CallSite, CD_MethodHandles_Lookup,
                CD_String, CD_MethodType, CD_String, CD_Object.arrayType()));
        var resolve = MethodHandleDesc.ofMethod(STATIC, ClassDesc.of("ConcatRecipeProbe"), "resolve",
                MethodTypeDesc.of(CD_Object, CD_MethodHandles_Lookup, CD_String, CD_Class));
        var first = DynamicConstantDesc.ofNamed(resolve, "first", CD_Object);
        var last = DynamicConstantDesc.ofNamed(resolve, "last", CD_Object);
        var fail = DynamicConstantDesc.ofNamed(resolve, "fail", CD_Object);
        var computed = DynamicConstantDesc.ofNamed(resolve, "pattern", CD_String);
        ConstantDesc[][] recipes = {
            {"\1"}, {"\1\1\1\1"}, {"\2\1\1"}, {"\1\1\2\2\2", first},
            {"\1\1\2", first, last}, {"\1\2", first, last}, {"\2\1\1\1\2", first, last},
            {"\1\1\1\2", fail}, {"\2\2", fail}, {computed, first, last},
            {"\2\1\1\2", first, last}, {"\1\2\1", NULL}, {NULL}
        };
        var type = MethodTypeDesc.of(CD_String, CD_int, CD_int);
        var bytes = ClassFile.of().build(ClassDesc.of("ConcatRecipes"), builder -> {
            builder.withVersion(55, 0);
            for (int i = 0; i < recipes.length; i++) {
                var site = DynamicCallSiteDesc.of(concat, "makeConcatWithConstants", type, recipes[i]);
                builder.withMethodBody("test" + i, MethodTypeDesc.of(CD_String), ClassFile.ACC_STATIC,
                        code -> code.iconst_1().iconst_2().invokedynamic(site).areturn());
            }
        });
        Files.write(Path.of(args[0], "ConcatRecipes.class"), bytes);
    }
}
