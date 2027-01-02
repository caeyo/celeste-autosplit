using System;
using System.Reflection;

namespace Probe
{
    internal static class Program
    {
        private static int Main(string[] args)
        {
            string command = args.Length == 1 ? args[0] : null;
            if (command != "host" && command != "dump")
            {
                Console.Error.WriteLine("usage: Probe.exe host|dump");
                return 2;
            }
            return Command.Run(() =>
            {
                Assembly game = Game.Load();
                if (command == "host")
                {
                    Game.PrepareAnchors(game);
                    Host.Run(game);
                }
                else
                {
                    Dump.Run(game);
                }
            });
        }
    }
}
