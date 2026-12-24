namespace App
{
	public enum Color
	{
		Red,
		Green,
	}

	public class Counter
	{
		private int count;

		public int Bump()
		{
			if (a) {}
//                  ^ 12
			if (count > 0)
			{
				count += 1;
			}
			else
			{
				count = 0;
			}
			return count;
		}

		public string Classify(int x)
		{
			switch (x)
			{
				case 1:
					return "one";
				default:
					return "many";
			}
		}

		public int Step()
		{
			#if FAST
			if (a) {}
//                  ^ 12
			return 2;
			#elif SLOW
			if (a) {}
//                  ^ 12
			return 3;
			#else
			if (a)
			{
				return 1;
			}
			return 0;
			#endif
		}
	}
}
