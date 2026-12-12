import java.lang.classfile.ClassFile;
import java.lang.constant.*;
import java.nio.file.*;
import static java.lang.constant.ConstantDescs.*;
import static java.lang.constant.DirectMethodHandleDesc.Kind.STATIC;

public class WriteConcatSites {
    public static void main(String[] args) throws Exception {
        var owner = ClassDesc.of("ConcatConstantProbe");
        var concat = MethodHandleDesc.ofMethod(STATIC, ClassDesc.of("java.lang.invoke.StringConcatFactory"),
                "makeConcatWithConstants", MethodTypeDesc.of(CD_CallSite, CD_MethodHandles_Lookup,
                CD_String, CD_MethodType, CD_String, CD_Object.arrayType()));
        var resolve = MethodHandleDesc.ofMethod(STATIC, owner, "resolve",
                MethodTypeDesc.of(CD_Object, CD_MethodHandles_Lookup, CD_String, CD_Class));
        var wide = MethodTypeDesc.of(CD_String, CD_long);
        var target = MethodHandleDesc.ofMethod(STATIC, CD_Long, "toString", wide);
        var metadata = DynamicCallSiteDesc.of(concat, "makeConcatWithConstants", wide,
                "\2/\2/\2/\2/\2/\1/\2", ClassDesc.of("ConcatConstantProbe$Marker"),
                ClassDesc.of("java.util.List"), CD_int.arrayType(), wide, target, 123);
        var unary = MethodTypeDesc.of(CD_String, CD_Object);
        var left = DynamicConstantDesc.ofNamed(resolve, "left", CD_Object);
        var right = DynamicConstantDesc.ofNamed(resolve, "right", CD_Object);
        var broken = DynamicConstantDesc.ofNamed(resolve, "broken", CD_Object);
        var shared = DynamicCallSiteDesc.of(concat, "makeConcatWithConstants", unary,
                "\2[\1]\2", left, right);
        var fail = DynamicCallSiteDesc.of(concat, "makeConcatWithConstants", unary, "\1/\2", broken);
        var missing = DynamicCallSiteDesc.of(concat, "makeConcatWithConstants", unary, "\2\1\2", left, NULL);
        var noArgs = MethodTypeDesc.of(CD_String);
        var primitives = DynamicCallSiteDesc.of(concat, "makeConcatWithConstants", noArgs, "\2/\2/\2",
                DynamicConstantDesc.ofNamed(resolve, "number", CD_int),
                DynamicConstantDesc.ofNamed(resolve, "letter", CD_char), "end");
        var pair = MethodTypeDesc.of(CD_String, CD_Object, CD_long);
        var computed = DynamicCallSiteDesc.of(concat, "makeConcatWithConstants", pair,
                DynamicConstantDesc.ofNamed(resolve, "pattern", CD_String), left, "tail");
        var empty = DynamicCallSiteDesc.of(concat, "makeConcatWithConstants", noArgs,
                DynamicConstantDesc.ofNamed(resolve, "empty", CD_String));
        var nullRecipe = DynamicCallSiteDesc.of(concat, "makeConcatWithConstants", noArgs, NULL);
        var invalid = DynamicCallSiteDesc.of(concat, "makeConcatWithConstants", unary, "unused");
        var invalidComputed = DynamicCallSiteDesc.of(concat, "makeConcatWithConstants", noArgs,
                DynamicConstantDesc.ofNamed(resolve, "badPattern", CD_String));
        var bytes = ClassFile.of().build(ClassDesc.of("ConcatSites"), builder -> {
            builder.withVersion(55, 0);
            builder.withMethodBody("computed", pair, ClassFile.ACC_STATIC,
                    code -> code.aload(0).lload(1).invokedynamic(computed).areturn());
            builder.withMethodBody("empty", noArgs, ClassFile.ACC_STATIC,
                    code -> code.invokedynamic(empty).areturn());
            builder.withMethodBody("nullRecipe", noArgs, ClassFile.ACC_STATIC,
                    code -> code.invokedynamic(nullRecipe).areturn());
            builder.withMethodBody("invalid", unary, ClassFile.ACC_STATIC,
                    code -> code.aload(0).invokedynamic(invalid).areturn());
            builder.withMethodBody("invalidComputed", noArgs, ClassFile.ACC_STATIC,
                    code -> code.invokedynamic(invalidComputed).areturn());
            builder.withMethodBody("metadata", wide, ClassFile.ACC_STATIC,
                    code -> code.lload(0).invokedynamic(metadata).areturn());
            for (String name : new String[]{"first", "second"}) {
                builder.withMethodBody(name, unary, ClassFile.ACC_STATIC,
                        code -> code.aload(0).invokedynamic(shared).areturn());
            }
            builder.withMethodBody("primitives", noArgs, ClassFile.ACC_STATIC,
                    code -> code.invokedynamic(primitives).areturn());
            builder.withMethodBody("missing", unary, ClassFile.ACC_STATIC,
                    code -> code.aload(0).invokedynamic(missing).areturn());
            builder.withMethodBody("failure", unary, ClassFile.ACC_STATIC,
                    code -> code.aload(0).invokedynamic(fail).areturn());
        });
        Files.write(Path.of(args[0], "ConcatSites.class"), bytes);
    }
}
