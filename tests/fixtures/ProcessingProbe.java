import java.lang.annotation.Annotation;
import java.util.*;
import javax.annotation.processing.*;
import javax.lang.model.SourceVersion;
import javax.lang.model.element.*;
import javax.lang.model.util.*;
import javax.tools.Diagnostic.Kind;

@SupportedOptions({"first","second"})
@SupportedAnnotationTypes({"java.base/java.lang.Override","java.lang.Deprecated"})
@SupportedSourceVersion(SourceVersion.RELEASE_8)
public class ProcessingProbe extends AbstractProcessor implements Messager, ProcessingEnvironment, RoundEnvironment {
    public void printMessage(Kind k, CharSequence m) { System.out.println(k+" "+m); }
    public void printMessage(Kind k, CharSequence m, Element e) { System.out.println(k+" element "+m); }
    public void printMessage(Kind k, CharSequence m, Element e, AnnotationMirror a) {}
    public void printMessage(Kind k, CharSequence m, Element e, AnnotationMirror a, AnnotationValue v) {}
    public boolean process(Set<? extends TypeElement> a, RoundEnvironment r) { return false; }
    public Set<? extends Element> getElementsAnnotatedWith(TypeElement t) { return Collections.singleton(null); }
    public Set<? extends Element> getElementsAnnotatedWith(Class<? extends Annotation> c) { return Collections.singleton(null); }
    public Set<? extends Element> getRootElements() { return Collections.emptySet(); }
    public boolean errorRaised() { return false; }
    public boolean processingOver() { return false; }
    public Map<String,String> getOptions() { return Collections.emptyMap(); }
    public Messager getMessager() { return this; }
    public Filer getFiler() { return null; }
    public Elements getElementUtils() { return null; }
    public Types getTypeUtils() { return null; }
    public SourceVersion getSourceVersion() { return SourceVersion.RELEASE_8; }
    public Locale getLocale() { return Locale.US; }
    static class Unspecified extends ProcessingProbe {}
    @SupportedOptions({"one","one"})
    @SupportedAnnotationTypes({"module/a","other/a","b","b"})
    static class Repeated extends ProcessingProbe {}

    public static void main(String[] args) throws Exception {
        ProcessingProbe p = new ProcessingProbe();
        ProcessingProbe missing = new Unspecified();
        System.out.println(missing.getSupportedAnnotationTypes().isEmpty());
        missing.init(p);
        System.out.println(missing.getSupportedAnnotationTypes().isEmpty());
        System.out.println(missing.getSupportedSourceVersion());
        ProcessingProbe repeated = new Repeated();
        repeated.init(p);
        System.out.println(repeated.getSupportedOptions().size());
        System.out.println(repeated.getSupportedAnnotationTypes().size());
        System.out.println(p.isInitialized());
        System.out.println(p.getSupportedOptions().contains("first"));
        System.out.println(p.getSupportedSourceVersion());
        try { p.init(null); } catch (NullPointerException expected) { System.out.println("null"); }
        p.init(p);
        System.out.println(p.isInitialized() && p.processingEnv == p);
        System.out.println(p.getSupportedAnnotationTypes().contains("java.lang.Override"));
        System.out.println(p.getSupportedAnnotationTypes().size());
        System.out.println(p.getCompletions(null,null,null,null).iterator().hasNext());
        try { p.init(p); } catch (IllegalStateException e) { System.out.println(e.getMessage()); }
        System.out.println(p.isPreviewEnabled());
        p.printError("bad"); p.printWarning("warning", null); p.printNote("info");
        Set<Class<? extends Annotation>> types = new LinkedHashSet<>();
        types.add(Deprecated.class); types.add(Override.class);
        System.out.println(p.getElementsAnnotatedWithAny(types).size());
        System.out.println(p.getElementsAnnotatedWithAny(new TypeElement[]{null,null}).size());
        try { throw new FilerException("twice"); } catch (java.io.IOException e) { System.out.println(e.getMessage()); }
        System.out.println(Generated.class.getMethod("comments").getDefaultValue().equals(""));
        System.out.println(Filer.class.getMethod("createClassFile",CharSequence.class,Element[].class).isVarArgs());
    }
}
