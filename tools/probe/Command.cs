using System;

namespace Probe
{
    internal static class Command
    {
        public static int Run(Action command)
        {
            try
            {
                command();
                return 0;
            }
            catch (Exception e)
            {
                Console.WriteLine(e is ProbeException ? e.Message : e.ToString());
                Console.WriteLine("probe: failed");
                return 1;
            }
            finally
            {
                Console.Out.Flush();
            }
        }
    }

    internal sealed class ProbeException : Exception
    {
        public ProbeException(string message) : base(message)
        {
        }
    }
}
