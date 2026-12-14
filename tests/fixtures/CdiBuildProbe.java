import jakarta.enterprise.inject.build.compatible.spi.*;
import jakarta.enterprise.lang.model.AnnotationInfo;
import jakarta.enterprise.lang.model.AnnotationMember;
import jakarta.enterprise.lang.model.declarations.ClassInfo;
import jakarta.enterprise.lang.model.declarations.FieldInfo;
import jakarta.enterprise.lang.model.types.PrimitiveType;
import jakarta.enterprise.lang.model.types.Type;
import java.lang.annotation.Annotation;
import java.util.*;
import java.util.function.Predicate;

public class CdiBuildProbe {
    public static final class Extension implements BuildCompatibleExtension {
        @Discovery public void discover(ScannedClasses scanned) {
            scanned.add("probe.Extra");
        }
    }

    static final class Field implements FieldConfig {
        int edits;
        public FieldInfo info() { return null; }
        public FieldConfig addAnnotation(Class<? extends Annotation> type) { edits++; return this; }
        public FieldConfig addAnnotation(AnnotationInfo info) { edits++; return this; }
        public FieldConfig addAnnotation(Annotation instance) { edits++; return this; }
        public FieldConfig removeAnnotation(Predicate<AnnotationInfo> filter) { edits++; return this; }
        public FieldConfig removeAllAnnotations() { edits++; return this; }
    }

    static final class NumberType implements PrimitiveType {
        public String name() { return "int"; }
        public PrimitiveKind primitiveKind() { return PrimitiveKind.INT; }
        public boolean hasAnnotation(Class<? extends Annotation> type) { return false; }
        public boolean hasAnnotation(Predicate<AnnotationInfo> predicate) { return false; }
        public <T extends Annotation> AnnotationInfo annotation(Class<T> type) { return null; }
        public <T extends Annotation> Collection<AnnotationInfo> repeatableAnnotation(Class<T> type) {
            return Collections.emptyList();
        }
        public Collection<AnnotationInfo> annotations(Predicate<AnnotationInfo> filter) {
            return Collections.emptyList();
        }
        public Collection<AnnotationInfo> annotations() { return Collections.emptyList(); }
    }

    static final class Info implements AnnotationInfo {
        public ClassInfo declaration() { return null; }
        public boolean hasMember(String name) { return name.equals("value"); }
        public AnnotationMember member(String key) { System.out.println(key); return null; }
        public Map<String,AnnotationMember> members() { return Collections.emptyMap(); }
    }

    public static void main(String[] args) {
        for (BuildCompatibleExtension e : ServiceLoader.load(BuildCompatibleExtension.class)) {
            ((Extension)e).discover(name -> System.out.println(name));
        }
        Field field = new Field();
        DeclarationConfig config = field;
        System.out.println(config.addAnnotation(Deprecated.class).removeAllAnnotations() == field);
        System.out.println(field.edits);
        Type t = new NumberType();
        System.out.println(t.isType() && t.isPrimitive() && t.asPrimitive().isInt());
        System.out.println(t.isArray() || t.isDeclaration() || t.asPrimitive().isLong());
        try { t.asArray(); throw new AssertionError(); }
        catch (IllegalStateException expected) { System.out.println(expected.getMessage()); }
        AnnotationInfo annotation = new Info();
        System.out.println(annotation.hasValue());
        annotation.value();
        System.out.println(AnnotationMember.Kind.values().length);
    }
}
