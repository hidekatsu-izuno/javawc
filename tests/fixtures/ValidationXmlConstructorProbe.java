import jakarta.validation.*;
import java.util.Locale;
public class ValidationXmlConstructorProbe {
    static int calls;
    public static class Broken implements MessageInterpolator {
        public Broken(){calls++;throw new IllegalStateException("bad");}
        public String interpolate(String text,Context ctx) {return text;}
        public String interpolate(String text,Context ctx,Locale locale) {return text;}
    }
    static void check(Configuration<?> c){
        try(ValidatorFactory f=c.buildValidatorFactory()){
            System.out.println("built "+calls);
        }catch(RuntimeException e){
            for(Throwable t=e;t!=null;t=t.getCause())
                System.out.println(t.getClass().getName()+" "+t.getMessage());
            System.out.println("calls "+calls);
        }
    }
    public static void main(String[] args){
        var config=Validation.byDefaultProvider().configure();
        System.out.println(config.getBootstrapConfiguration().getMessageInterpolatorClassName()+" "+calls);
        check(config);
        check(config.messageInterpolator(config.getDefaultMessageInterpolator()));
        check(Validation.byDefaultProvider().configure().ignoreXmlConfiguration());
    }
}
